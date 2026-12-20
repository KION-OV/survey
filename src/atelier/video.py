"""Schärfste Bilder über die ganze Zeitachse. Zeitstempel im Original, keine Auswertung der Tonspur."""
import sys
import json
import bisect
import cv2
import numpy as np

def keyframes(job):
    cv2.setNumThreads(1)
    clip = cv2.VideoCapture(job["name"])
    try:
        if not clip.isOpened():
            raise ValueError("Video konnte nicht geöffnet werden.")
        fps, count = clip.get(cv2.CAP_PROP_FPS), clip.get(cv2.CAP_PROP_FRAME_COUNT)
        if not (fps > 0 and count > 0):
            raise ValueError("Keine gültige Bildrate oder Bildanzahl.")
        start = job["von"]
        end = min(job["bis"] or count / fps, count / fps)
        if start >= end:
            raise ValueError("Zeitbereich liegt außerhalb des Videos.")
        n = min(job["n"], max(1, int((end-start)*fps)))
        # Bei einer Nachsicht neue Zeitlagen im selben Original vorziehen.
        bekannt=sorted(set(job.get("bekannt",[])))
        abstand=max(0.08,min(0.60,(end-start)/(n*6)),0.9/fps)
        if start > 0:
            clip.set(cv2.CAP_PROP_POS_MSEC, start*1000)
        step = max(1, int(fps/7), int((end-start)*fps/(n*75)))
        frames = []
        last_ix = -1
        best = -1.
        chosen = None
        def save():
            if chosen is None:
                return
            t, frame = chosen
            name = "clip-{}-{}.jpg".format(job["nr"], len(frames))
            if not cv2.imwrite(name, frame, [cv2.IMWRITE_JPEG_QUALITY, 96]):
                raise IOError("Einzelbild nicht speicherbar.")
            frames.append((len(frames), round(t, 6)))
        i = 0
        while clip.grab():
            i += 1
            if (i-1) % step:
                continue
            ok, frame = clip.retrieve()
            if not ok:
                continue
            t = clip.get(cv2.CAP_PROP_POS_MSEC)/1000
            if not np.isfinite(t) or t <= 0:
                t = (clip.get(cv2.CAP_PROP_POS_FRAMES)-1) / fps
            if t < start-1e-5:
                continue
            if t >= end:
                break
            pos = max(0.,(t-start)*n/(end-start))
            ix = min(int(pos), n-1)
            if ix != last_ix:
                save()
                last_ix = ix
                best, chosen = -1., None
            faktor=1.
            if bekannt:
                j=bisect.bisect_left(bekannt,t)
                luecke=min(abs(t-u) for u in bekannt[max(0,j-1):j+1])
                if luecke<abstand or (frames and t-frames[-1][1]<abstand):
                    continue
                faktor=min(1.,luecke/max(2*abstand,(end-start)/(n*2.7)))
            if max(frame.shape[:2]) > 2200:
                ratio = 2200/max(frame.shape[:2])
                frame = cv2.resize(frame, None, fx=ratio, fy=ratio, interpolation=cv2.INTER_AREA)
            grey = cv2.cvtColor(frame, cv2.COLOR_BGR2GRAY)
            # Überwiegend schwarze oder weiße Ausblendungen abwerten.
            usable = np.mean((grey > 15) & (grey < 248))
            score = cv2.Laplacian(grey, cv2.CV_32F).var() * usable * (1.-.6*abs(pos-ix-.5)) * faktor
            if score > best:
                chosen, best = (t, frame), score
        save()
        return frames
    finally:
        clip.release()

def beleg(job):
    """Zeige nur das Einzelbild zum gespeicherten Präsentationszeitpunkt."""
    cv2.setNumThreads(1)
    clip=cv2.VideoCapture(job["name"])
    try:
        t=float(job["zeit"])
        fps=clip.get(cv2.CAP_PROP_FPS)
        if not clip.isOpened() or fps<=0 or not np.isfinite(t) or t<0:
            raise ValueError("Zeit oder Videoquelle ungültig.")
        if t>1:
            clip.set(cv2.CAP_PROP_POS_MSEC,(t-1)*1000)
        for _ in range(max(200, int(4*fps))):
            if not clip.grab():
                break
            stamp=clip.get(cv2.CAP_PROP_POS_MSEC)/1000
            if not np.isfinite(stamp) or stamp<=0:
                stamp=(clip.get(cv2.CAP_PROP_POS_FRAMES)-1)/fps
            if abs(stamp-t)<=0.001:
                ok,frame=clip.retrieve()
                if "index" in job:
                    if not ok:
                        break
                    if max(frame.shape[:2]) > 2200:
                        ratio=2200/max(frame.shape[:2])
                        frame=cv2.resize(frame,None,fx=ratio,fy=ratio,interpolation=cv2.INTER_AREA)
                    if cv2.imwrite("wahl-{}.jpg".format(int(job["index"])),frame,[cv2.IMWRITE_JPEG_QUALITY,96]):
                        return stamp
                    break
                if ok and cv2.imwrite("beleg.png",frame):
                    return stamp
                break
            if stamp>t+0.001:
                break
        raise ValueError("Zeitstempel ist im Video nicht auffindbar.")
    finally:
        clip.release()

if __name__ == "__main__":
    job=json.load(sys.stdin)
    if "auswahl" in job:
        print(json.dumps([beleg(dict(name=job["name"],index=i,zeit=t)) for i,t in job["auswahl"]]))
    else:
        print(json.dumps(beleg(job) if "zeit" in job else keyframes(job)))
