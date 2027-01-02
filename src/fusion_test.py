"""Synthetic measurements for the same embedded Python entry point as the desktop app."""
import json
from pathlib import Path
import tempfile
import unittest

import numpy as np


def wall(left=120, sill=80, filled=False, depth=0.):
    # Integer centimetre coordinates avoid testing rounding of a fixture.
    x,z=np.meshgrid(np.arange(0,481,4),np.arange(0,321,4))
    keep=np.ones(x.shape,dtype=bool) if filled else ~((x>left)&(x<260)&(z>sill)&(z<220))
    return np.column_stack([x[keep]/100,np.full(keep.sum(),depth),z[keep]/100])


class Fusion(unittest.TestCase):
    geom=[0.,0.,0.,0.,4.8,3.2,0.]

    @classmethod
    def setUpClass(cls):
        cls.worker={"__name__":"survey"}
        for name in ("pilot.py","spatial.py","bildkanten.py", "scan.py"):
            path=Path(__file__).with_name(name)
            exec(compile(path.read_text(encoding="utf-8"),str(path),"exec"),cls.worker)

    def setUp(self):
        temp=tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.worker["cache"]=lambda:Path(temp.name)

    def test_fixed_camera(self):
        spec=dict(source="Prüffeld K",imagePx=[4000,3000],sensorMm=[8,6],
                  focalMm=10.,principalMm=[4.,3.],correctionMm=[.002,-.000002])
        fixed=self.worker["fixed_calibration"](spec)
        self.assertEqual(fixed["parameters"],[2500.,2500.,1000.,750.])
        self.assertTrue(np.allclose(fixed["correction"],[.2,-.02,.5]))
        camera=dict(camera="PINHOLE",parameters=fixed["parameters"],
                    rawCorrection=fixed["correction"],center=[0.,0.,0.],
                    worldToCamera=np.eye(3,4).tolist())
        cal=self.worker["calibration"](camera)
        xy=np.array([[1000.,750.],[0.,0.],[1904.,1331.],[100.,750.]])
        rays,ok=self.worker["unproject"](xy,cal)
        self.assertTrue(ok.all())
        self.assertAlmostEqual(rays[-1,0],-.36*(1.+.2*.36**2-.02*.36**4),12)
        restored=self.worker["camera_pixels"](rays[:,:2],cal[2],cal[3])
        self.assertTrue(np.allclose(restored,xy,atol=1.e-9,rtol=0.))
        with self.assertRaises(ValueError):
            self.worker["camera_pixels"](np.array([[.9,0.]]),cal[2],cal[3])
        files=[]
        group=dict(sameLens=True,metric=False,knownCamera=spec,cameras={})
        for i in ("foto-a","foto-b","foto-c"):
            group["cameras"][i]=dict(camera,sha=i,view=i)
            files.append(dict(sha=i,observations=[dict(view=i,scale=.5,sourceSize=[4000,3000],
                                                        viewSize=[2000,1500])]))
        check=self.worker["check_fixed_group"]
        check(group,files)
        for changes in (dict(source=""),dict(principalMm=[9.,3.]),dict(focalMm=0.),
                        dict(correctionMm=[-.1,.002]),dict(unused=1),dict(correctionMm=[])):
            with self.assertRaises(ValueError):
                self.worker["fixed_calibration"](dict(spec,**changes))
        with self.assertRaises(ValueError):
            check(dict(cameras=group["cameras"]),files)
        with self.assertRaises(ValueError):
            check(dict(group,knownCamera=dict(spec,focalMm=10.1)),files)
        with self.assertRaises(ValueError):
            check(group,files[1:]+[files[1]])
        files[-1]["observations"][0]["sourceSize"]=[3999,3000]
        with self.assertRaises(ValueError):
            check(group,files)
        with self.assertRaises(ValueError):
            self.worker["ingest"](dict(paths=[],knownCamera=spec,sameLens=False))

    def run_job(self,job):
        before=json.dumps(job,allow_nan=False)
        result=self.worker["spatial"](job)
        self.assertEqual(json.dumps(job,allow_nan=False),before)
        return json.loads(json.dumps(result,allow_nan=False))

    def block(self,run,points,shift=0.,frames=None,scale=1.):
        translation=np.array([shift,0.,0.])
        raw=(points-translation)/scale
        group=dict(key=self.worker["store_cloud"](raw),size=len(raw),metric=frames is None)
        files=[]
        if frames is None:
            group.update(source=run,station=0)
            files.append(dict(sha=run,file=f"{run}.xyz"))
        else:
            # One JPEG and/or multiple PTS from the same film. The same
            # camera numbers and view names occur again on the next visit.
            cameras={}
            tracks=[]
            for i,pts in enumerate(frames):
                view=f"{i:06d}.jpg"
                sha="still" if pts is None else "video"
                file="probe/foto.jpg" if pts is None else r"probe\film.mp4"
                obs=dict(view=view) if pts is None else dict(view=view,pts=pts,seconds=pts/20)
                files.append(dict(sha=sha,file=file,observations=[obs]))
                center=(np.array([.5+i*1.1,-3.,1.4])-translation)/scale
                cameras[str(i+1)]=dict(view=view,sha=sha,center=center.tolist())
                ray=raw-center
                px=600+500*ray[:,0]/ray[:,1]
                py=400-500*ray[:,2]/ray[:,1]
                tracks.append(np.column_stack([np.arange(len(raw)),np.full(len(raw),i+1),px,py]))
            group.update(index=7,cameras=cameras,
                         tracks=self.worker["store_cloud_raw"](np.concatenate(tracks)))
        matrix=np.eye(4)
        matrix[:3,:3]*=scale
        matrix[:3,3]=translation
        return dict(run=run,groups=[group],files=files,
                    registration=[dict(matrix=matrix.tolist(),maximum=.003,limitM=.01)])

    def joint(self,base,new,geom=None):
        return self.run_job(dict(action="joint",base="base",blocks=[base,new],
                                 geom=geom or self.geom,resolution=.012))

    def test_connected_raw_station(self):
        # The floor and ceiling continue through a full-height passage.
        # Neither is evidence for a wall across the opening.
        import copy
        z=np.arange(0.,2.81,.06)
        u=np.arange(0.,5.01,.06)
        v=np.arange(0.,4.01,.06)
        def panel(a,b,axis,k):
            x,y=np.meshgrid(a,b)
            rows=np.insert(np.column_stack([x.ravel(),y.ravel()]),axis,k,axis=1)
            return rows
        p=panel(u,z,1,0.)
        points=np.vstack([p[(p[:,0]<=2.)|(p[:,0]>=3.)],panel(u,z,1,4.),
                          panel(v,z,0,0.),panel(v,z,0,5.),panel(u,v,2,0.),panel(u,v,2,2.8)])
        rng=np.random.default_rng(42)
        model=points.copy()
        points+=rng.normal(0,.002,points.shape)
        path=self.worker["cache"]()/"unterbrochen.xyz"
        np.savetxt(path,points)
        capture=self.run_job(dict(action="capture",paths=[str(path)],unit="m"))
        job=dict(action="local_scan",group=capture["groups"][0],file=capture["files"][0],
                 paths=[str(path)],resolution=.018)
        data=self.run_job(job)
        self.assertFalse(data["passed"])
        self.assertNotIn("registration",data)
        self.assertEqual(data["frame"],"station")
        self.assertEqual(data["size"],len(points))
        self.assertIsNone(data["grid"])
        walls=[d for d in data["items"] if d["kind"]=="Wand"]
        self.assertGreaterEqual(len(walls),5)
        front=[]
        for d in walls:
            self.assertTrue(d["quality"]["local"])
            self.assertIsNone(d["quality"]["controlMaxM"])
            self.assertFalse(d["holes"])
            x,y,_,a,w,h,_=d["geom"]
            if abs(y)<.1 and abs(a)<2:
                self.assertFalse(x<2.1 and x+w>2.9)
                front.append((x,w))
        self.assertEqual(len(front),2)
        # Compare the same workflow after fitting. These targets come from the
        # exact design before adding independent deterministic scan noise.
        refs=[]
        for i,control in enumerate([[0.,0.,0.],[5.,0.,0.],[0.,4.,0.],[5.,4.,2.8]]):
            key=int(np.argmin(np.linalg.norm(model-control,axis=1)))
            refs.append(dict(label=f"F{i}",index=key,group=0,target=model[key].tolist(),check=i==3))
        fit=dict(action="fit",groups=capture["groups"],files=capture["files"],refs=refs,
                 limit=.016,resolution=.018)
        registered=self.run_job(fit)
        self.assertTrue(registered["passed"])
        self.assertTrue(any("patch" in obj["quality"] for obj in registered["items"]))
        self.assertFalse(any(d["kind"]=="Wand" and abs(d["geom"][1])<.1 and abs(d["geom"][3])<2
                             and d["geom"][0]<2.1 and d["geom"][0]+d["geom"][4]>2.9
                             for d in registered["items"]))
        fit["refs"][-1]["target"][1]+=.15
        blocked=self.run_job(fit)
        self.assertFalse(blocked["passed"])
        self.assertFalse(blocked["items"])
        for k,x,y,z in data["preview"][:10]:
            np.testing.assert_allclose(points[int(k)],[x,y,z])
        idx,size=self.worker["local_rows"](points,.018,300)
        self.assertEqual(len(set(idx)),300)
        self.assertGreater(size,0.)
        bad=copy.deepcopy(job)
        bad["group"]["metric"]=False
        with self.assertRaises(ValueError):self.run_job(bad)
        path.write_text("changed")
        with self.assertRaises(ValueError):self.run_job(job)

    def test_manual_images(self):
        import copy
        import cv2 as cv
        block=self.block("trial",wall(),frames=[None,10,20,30])
        group=block["groups"][0]
        files=[]
        paths=[]
        targets=[[.511,0.,.458],[3.639,0.,.718],[1.113,0.,2.81],[3.473,0.,2.502]]
        refs=[dict(group=0,label=f"P{i}",index=None,marks=[],target=p,check=i==3)
              for i,p in enumerate(targets)]
        rotation=np.array([[1.,0.,0.],[0.,0.,-1.],[0.,1.,0.]])
        for i,cam in enumerate(group["cameras"].values()):
            c=np.array(cam["center"])
            path=self.worker["cache"]()/f"test{i}.jpg"
            image=np.full((800,1200),80+i*20,np.uint8)
            for ref in refs:
                x,y,z=rotation@(ref["target"]-c)
                xy=[600+500*x/z,400+500*y/z]
                cv.circle(image,tuple(np.rint(xy).astype(int)),3,255,-1)
                ref["marks"].append(dict(view=cam["view"],xy=xy))
            path.write_bytes(cv.imencode(".jpg",image)[1].tobytes())
            sha=self.worker["digest"](path)
            for ref in refs:
                ref["marks"][-1]["sha"]=sha
            cam.update(sha=sha,camera="SIMPLE_RADIAL",parameters=[500.,600.,400.,0.],
                       worldToCamera=np.column_stack([rotation,-rotation@c]).tolist())
            files.append(dict(file=path.name,sha=sha,observations=[dict(view=cam["view"],scale=1.,viewSize=[1200,800])]))
            paths.append(str(path))
        job=dict(action="fit",groups=[group],limit=.01,resolution=.012,files=files,paths=paths,refs=refs)
        output=self.run_job(job)
        self.assertTrue(output["passed"])
        self.assertLess(output["registration"][0]["checkMax"],1e-8)
        self.assertTrue(output["items"])
        self.assertEqual(len(output["registration"][0]["errors"][3]["marks"]),4)
        shot=self.run_job(dict(action="frame",file=files[0],paths=paths,frame=0,marking=refs[0]["marks"][0]))
        self.assertEqual(cv.imdecode(np.frombuffer(bytes.fromhex(shot["image"]),dtype=np.uint8),0).shape,(800,1200))
        shifted=copy.deepcopy(job)
        shifted["refs"][3]["target"][0]+=.15
        result=self.run_job(shifted)
        self.assertFalse(result["passed"])
        self.assertAlmostEqual(result["registration"][0]["checkMax"],.15)
        self.assertEqual(result["registration"][0]["matrix"],output["registration"][0]["matrix"])
        wrong=copy.deepcopy(job)
        wrong["refs"][3]["marks"][1]["xy"][1]+=8.
        wrong["limit"]=.05
        result=self.run_job(wrong)
        self.assertLess(result["registration"][0]["checkMax"],.05)
        self.assertFalse(result["passed"])
        self.assertFalse(result["items"])
        for which in ("twice","same","pts","outside","two","backward","mixed"):
            query=copy.deepcopy(job)
            ref=query["refs"][3]
            marks=ref["marks"]
            if which=="twice":marks[0]=marks[1]
            if which=="same":ref["marks"]=query["refs"][0]["marks"]
            if which=="pts":marks[0]["pts"]=0
            if which=="outside":marks[0]["xy"][0]=-1
            if which=="two":del marks[2:]
            if which=="backward":query["groups"][0]["cameras"]["2"]["worldToCamera"][2][1]=-1
            if which=="mixed":ref["index"]=10
            with self.assertRaises(ValueError,msg=which):self.run_job(query)
        Path(paths[0]).write_bytes(b"changed")
        with self.assertRaises(ValueError):self.run_job(job)

    def test_registered_mixed_sources_keep_model_point_and_crop(self):
        points=wall()
        extra=np.array([[1.8,.009,1.4],[2.,.009,1.6],[2.2,.009,1.8]])
        blocks=[self.block("scan",points),
                self.block("images",np.vstack([points,extra]),shift=1.,frames=[None,0,20],scale=2.)]
        groups=[b["groups"][0] for b in blocks]
        refs=[]
        for group in range(2):
            for label,idx in enumerate((0,120,len(points)-1,len(points)-121)):
                refs.append(dict(label=f"P{label}",group=group,index=idx,
                                 target=points[idx].tolist(),check=label==3))
        job=dict(action="fit",groups=groups,refs=refs,limit=.01,resolution=.012,
                 files=[rec for block in blocks for rec in block["files"]],
                 bounds=[[-.01,-.003,-.01],[4.81,.003,3.21]])
        result=self.run_job(job)
        self.assertTrue(result["passed"])
        item,=result["items"]
        self.assertEqual(item["geom"][6],0.)
        edge,=item["quality"]["edges"]
        np.testing.assert_allclose(edge["rect"],[1.2,.8,1.4,1.4],atol=1.e-7)
        self.assertEqual(item["quality"]["fusion"]["sources"][1]["model"],7)
        self.assertEqual(item["quality"]["fusion"]["sources"][0]["file"],"scan.xyz")
        views=item["quality"]["images"][0]["views"]
        self.assertEqual({v["file"] for v in views},{"foto.jpg","film.mp4"})
        self.assertEqual([(v["pts"],v["seconds"]) for v in views if "pts" in v],[(0,0.),(20,1.)])
        self.assertEqual(edge["images"][0]["contrary"],0)
        for rim in edge["rims"]:
            self.assertEqual(rim["status"],"consistent")
            self.assertGreater(rim["uncertaintyM"],.03)
            vote=rim["sources"][1]
            self.assertGreaterEqual(vote["minAngleDeg"],1.5)
            self.assertEqual(len(vote["views"]),3)
            source_point=self.run_job(dict(action="observe",group=groups[1],point=vote["index"],
                                           paths=[],files=[]))
            self.assertTrue(source_point["metadataOnly"])
            self.assertNotIn("image",source_point)
            self.assertEqual(len(source_point["pixels"]),3)
            self.assertAlmostEqual(points[vote["index"],[0,2][rim["side"]//2]],vote["positionM"])
        del job["bounds"]
        del job["files"]  # Older fit jobs only carried the model's view names.
        item,=self.run_job(job)["items"]
        self.assertFalse(item["holes"])
        self.assertIn("infill",item["quality"]["unresolved"][0]["issues"])

    def test_intersection_rows_remain_checkable_after_extracting_the_first_wall(self):
        front=wall(filled=True)
        station,z=np.meshgrid(np.arange(4,201,4),np.arange(0,321,4))
        side=np.column_stack([np.zeros(z.size),station.ravel()/100,z.ravel()/100])

        def corner(front):
            pts=np.vstack([front,side])
            refs=np.column_stack([np.zeros(len(pts),dtype=int),np.arange(len(pts))])
            faces=self.worker["segment"](pts,refs,.012)
            match,=(f for f in faces if f["kind"]=="Wand" and f["geom"][4]<3)
            return match

        result=corner(front)
        self.assertAlmostEqual(result["geom"][4],2.)
        rim,=result["quality"]["sharedRims"]
        self.assertTrue(result["quality"]["x"]["weak"])
        self.assertEqual(rim["bands"],10)
        self.assertAlmostEqual(rim["extensionM"],.04)
        self.assertTrue(all(i<len(front) and np.allclose(front[i,:2],0.) for _,i in rim["indices"]))
        # A few isolated returns along the presumed corner cannot close it.
        partial=corner(front[(front[:,0]>0.) | (front[:,2]<1.)])
        self.assertNotIn("sharedRims",partial["quality"])
        self.assertAlmostEqual(partial["geom"][4],1.96)

    def test_shifted_jamb_is_not_outvoted_by_density(self):
        base=self.block("base",np.repeat(wall(),4,axis=0))
        new=self.block("new",wall(left=128),shift=1.)
        item=self.joint(base,new)
        self.assertFalse(item["holes"])
        gap,=item["quality"]["unresolved"]
        self.assertEqual(gap["retake"]["side"],0)
        self.assertIn(0,gap["openSides"])
        self.assertIsNone(gap["rims"][0]["positionM"])
        self.assertAlmostEqual(gap["rims"][0]["spreadM"],.08)
        self.assertEqual(gap["rims"][0]["status"],"conflict")
        # A continuous face in the second station must not erase the finding.
        item=self.joint(base,self.block("new",wall(filled=True),shift=1.))
        self.assertFalse(item["holes"])
        self.assertIn("infill",item["quality"]["unresolved"][0]["issues"])

    def test_missing_sill_follow_up_and_reversed_wall(self):
        base=self.block("base",wall(sill=-1))
        gap,=self.joint(base,self.block("new",wall(sill=-1),shift=1.))["quality"]["unresolved"]
        self.assertEqual(gap["retake"]["side"],2)
        self.assertIsNone(gap["rims"][2]["positionM"])
        geom=[4.8,0.,0.,180.,4.8,3.2,.2]
        item=self.joint(base,self.block("new",wall(),shift=1.),geom)
        self.assertEqual(item["quality"]["frame"],geom)
        self.assertEqual(item["geom"],geom[:6]+[0.])
        rect,=item["holes"]
        np.testing.assert_allclose(rect,[2.2,.8,1.4,1.4],atol=1.e-7)
        self.assertEqual(item["quality"]["edges"][0]["rimGroups"][2],[1])
        unrelated=wall()
        item=self.joint(self.block("base",wall()),self.block("new",unrelated[unrelated[:,0]<.5]))
        self.assertFalse(item["holes"])
        self.assertIn("noCommonRim",item["quality"]["unresolved"][0]["issues"])

    def test_projected_lines_localise_only_a_search(self):
        # Four calibrated views of a plain rectangle. On a continuous plane
        # the same lines are paint. Without points they remain a search region.
        import cv2 as cv
        from types import SimpleNamespace
        area=self.worker["cache"]()
        cameras={}
        views=[]
        rot=np.array([[1.,0.,0.],[0.,0.,-1.],[0.,1.,0.]])
        for i in range(4):
            center=np.array([1.5+i*.5,-3.,1.4])
            pts=np.array([[1.2,0.,.8],[2.6,0.,2.2]])
            local=(pts-center)@rot.T
            uv=local[:,:2]/local[:,2,None]*510+[400,300]
            image=np.full((600,800),189,np.uint8)
            cv.rectangle(image,*np.round(uv).astype(int),45,-1)
            path=area/f"{i}.jpg"
            path.write_bytes(cv.imencode(".jpg",image)[1].tobytes())
            raw=cv.imdecode(np.frombuffer(path.read_bytes(),dtype=np.uint8),0)
            lines=self.worker["frame_edges"](cv.imdecode(cv.imencode(".jpg",raw,[cv.IMWRITE_JPEG_QUALITY,96])[1],0))
            name=f"{i:06d}.jpg"
            cameras[str(i)]=dict(camera="SIMPLE_RADIAL",parameters=[510,400,300,0.],
                center=center.tolist(),worldToCamera=np.column_stack([rot,-rot@center]).tolist(),
                imageEdges=lines,view=name,sha=self.worker["digest"](path))
            views.append(dict(view=name,observations=24,file=path.name))
        source=SimpleNamespace(images=True,report=dict(matrix=np.eye(4)),group=dict(key="local",cameras=cameras))
        axes=self.worker["face_axes"](self.geom,None)
        def detect(filled):
            x,_,z=wall(filled=filled).T
            seeds=[]
            self.worker["image_seeds"](seeds,{0:source},{0:views},self.geom,axes,.03,x,z,x>=0,.06)
            return seeds
        self.assertFalse(detect(True))
        seed,=detect(False)
        np.testing.assert_allclose(seed["rect"],[1.2,.8,1.4,1.4],atol=.02)
        record=dict(issues=[])
        self.worker["attach_contours"](record,seed,.03)
        self.assertIn("imageOnly",record["issues"])
        side=record["imageContours"][0]["sides"][2]
        self.assertGreaterEqual(len(side["views"]),2)
        view=side["views"][0]
        cam=next(c for c in cameras.values() if c["view"]==view["view"])
        edge=dict(view=view["view"],sha=cam["sha"],side=2,key="local",
                  segments=[cam["imageEdges"][k] for k in view["lines"]])
        file=dict(file=view["file"],sha=cam["sha"],observations=[dict(view=cam["view"],scale=1.)])
        job=dict(file=file,frame=0,paths=[str(area/view["file"])],edge=edge)
        preview=self.worker["frame_evidence"](job)
        self.assertEqual(preview["side"],2)
        self.assertTrue(preview["image"])
        with self.assertRaises(ValueError):
            self.worker["frame_evidence"](dict(job,edge=dict(edge,segments=[[11,12,100,12]])))
        # A repeated camera centre provides no second perspective.
        for k in list(cameras):
            cameras[k]=dict(cameras["0"],view=cameras[k]["view"])
        self.assertFalse(detect(False))

    def test_parallel_edges_and_camera_sight(self):
        base=self.block("base",wall())
        z=np.linspace(.9,2.1,36)
        bars=np.vstack([np.column_stack([z*0+station,z*0+offset,z])
                        for station,offset in [(1.6,-.08),(2.2,.10)]])
        new=self.block("new",np.vstack([wall(),bars]),shift=.5,frames=[None,0,1])
        item=self.joint(base,new)
        self.assertFalse(item["holes"])
        gap,=item["quality"]["unresolved"]
        self.assertIn("multipleEdges",gap["issues"])
        self.assertEqual(sorted(round(v["positionM"],2) for v in gap["secondaryEdges"]),[1.6,2.2])
        self.assertEqual(gap["images"][0]["sight"]["foreground"]["points"],len(z))
        self.assertEqual(gap["images"][0]["sight"]["through"]["points"],len(z))
        # One camera pair to the left sees the same points in front of the
        # lower edge. With the third, opposite view above we must abstain.
        self.assertNotIn("views",gap["images"][0]["sight"]["foreground"]["lower"])
        pair=self.block("new",np.vstack([wall(),bars]),shift=.5,frames=[None,0])
        same=self.joint(base,pair)["quality"]["unresolved"][0]
        lower=same["images"][0]["sight"]["foreground"]["lower"]
        self.assertGreaterEqual(lower["points"],3)
        self.assertEqual(len(set(lower["indices"])),3)
        self.assertTrue(all(i>=len(wall()) for i in lower["indices"]))
        a,b=lower["views"]
        self.assertLess(a["angleDeg"]+3,b["angleDeg"])
        self.assertLess(b["angleDeg"],-5)
        self.assertEqual(b["pts"],0)
        self.assertNotEqual(a["view"],b["view"])
        self.assertEqual(item["evidence"][1]["jointGroup"],1)
        self.assertEqual(item["evidence"][1]["group"],0)
        depth=self.joint(self.block("base",wall(depth=-.009)),self.block("new",wall(depth=.009)))
        self.assertFalse(depth["holes"])
        self.assertIn("planeConflict",depth["quality"]["unresolved"][0]["issues"])

    def test_reused_points_frames_and_failed_control_do_not_supply_a_second_vote(self):
        base=self.block("base",wall(),frames=[0,20])
        with self.assertRaises(ValueError):
            self.joint(base,dict(base,run="new"))
        with self.assertRaises(ValueError):
            self.joint(base,self.block("new",wall(),shift=.5,frames=[20,40]))
        same_pose=self.block("new",wall(),shift=.5,frames=[20,40,60])
        cameras=same_pose["groups"][0]["cameras"]
        cameras["3"]["center"]=cameras["2"]["center"]
        with self.assertRaises(ValueError):
            self.joint(base,same_pose)
        new=self.block("new",wall(),shift=.5,frames=[20,40,60])
        item=self.joint(base,new)
        edge,=item["quality"]["edges"]
        self.assertEqual({v["view"] for v in edge["images"][1]["views"]},{"000001.jpg","000002.jpg"})
        self.assertEqual({v["pts"] for v in edge["images"][1]["views"]},{40,60})
        new_vote=edge["rims"][0]["sources"][1]
        self.assertEqual((new_vote["run"],new_vote["sourceGroup"]),("new",0))
        new["registration"][0]["maximum"]=.02
        with self.assertRaises(ValueError):
            self.joint(base,new)


if __name__=="__main__":
    unittest.main()
