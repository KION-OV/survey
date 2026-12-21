"""Lokale technische Prüfung des Seitenabrufs. Keine Modellaufrufe und keine Aufnahmen."""
import base64
import io
import json
import unittest
import wave
from unittest.mock import patch
import medium


def daten(von, bis):
    # Synthetischer WAV-Block mit absoluter Anfangszeit.
    f = io.BytesIO()
    with wave.open(f,"wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(16000)
        w.writeframes(bytes(2*round(16000*(bis-von))))
    return [{"type":"text","text":f"audio [{von}, {bis}]"},
            {"type":"audio","data":base64.b64encode(f.getvalue()).decode()}]


def seite(*inhalt, cursor=None):
    info = {"duration_seconds": 30, "has_audio": True, "frame_count": 0, "next_cursor": cursor}
    return [{"type":"text", "text":json.dumps(info)}, *inhalt]


class TestTon(unittest.TestCase):
    @patch.object(medium, "fortschritt")
    def test_zeitbereiche(self, _fortschritt):
        q = dict(nr=1, weg="original", tonspur=True, von=0., bis=30., ton=[], bildzeiten=[], details=[])
        quelle = medium.Server.__new__(medium.Server)
        leser = medium.Leser(quelle, {"ton":True})
        leser.quellen = [q]

        # Cursor trotz eines fehlenden Abschnitts. Ein überlappender Abruf
        # und der fehlende Ton vor dem ersten Zeitstempel bleiben unterscheidbar.
        with patch.object(quelle, "seite", side_effect=[
            seite(*daten(8.,20.), cursor="fortsetzung"), seite(*daten(18.,30.)),
            seite(*daten(.42,8.))
        ]) as abruf:
            teile = leser.fenster(q,0.,30.,0.,True)
            self.assertEqual(list(medium.fehlender_ton(q)), [(0.,8.)])
            hinweise = []
            medium.ergaenze_ton(leser,q,teile,hinweise)
            self.assertEqual(list(medium.fehlender_ton(q)), [(0.,.42)])
            self.assertIn("0.420",hinweise[0])
            self.assertEqual(abruf.call_count,3)
            self.assertEqual(abruf.call_args.args[0],dict(start=0.,end=8.,modalities=["audio"]))
            self.assertEqual(sum(v["type"]=="inputAudio" for v in teile),3)
        # Die erste Seite eines später abgewiesenen Abrufs darf weder
        # Beleg, Zeitintervall noch Verbrauch der lokalen Mediengrenzen ändern.
        vorher = json.dumps(q),leser.tonbytes,leser.gesamt
        with patch.object(quelle, "seite", side_effect=[
            seite(*daten(0.,.42),cursor="wiederholung"),seite(cursor="wiederholung")
        ]):
            with self.assertRaises(medium.Fehler):
                leser.nachsehen(q,0.,.42,0.,True)
        self.assertEqual((json.dumps(q),leser.tonbytes,leser.gesamt),vorher)

class TestModellserver(unittest.TestCase):
    def test_videoleser_nur_mit_gewählten_medien(self):
        import runpy
        from pathlib import Path
        adapter = runpy.run_path(str(Path(__file__).resolve().parents[2] / "ki" / "modellserver.py"))
        z = dict(modell="synthetisch", bilder=True, ton=True, werkzeuge=True, schema=False, limit=0)
        leser = medium.Leser(None, {"ton": True})
        leser.quellen = [dict(nr=1, weg="leser", von=0., bis=10., ton=[], bildzeiten=[], details=[])]
        paket = [dict(type="audio", url=medium.data_url("audio/wav", base64.b64decode(daten(1.,2.)[1]["data"])))]
        args = dict(medium=1, von=2., bis=3., fps=1., ton=False)
        call = dict(type="function", id="a", function=dict(name="video_ausschnitt", arguments=json.dumps(args)))
        def antwort(inhalt, aufrufe):
            return dict(choices=[dict(message=dict(role="assistant", content=inhalt, tool_calls=aufrufe))])
        ergebnis = dict(befund="Synthetisch", stellen=[], stiegen=[], offen=[])
        # Kein Netz und kein echter Film. Es werden nur die Teile des Requests kontrolliert.
        with patch.dict(adapter["chat"].__globals__, ziel=unittest.mock.Mock(
                side_effect=[antwort("",[call]),antwort(json.dumps(ergebnis),[])])) as funktionen:
            with patch.object(leser, "lokal", return_value=[medium.bilddaten("image/jpeg", b"test")]) as lokal:
                r = adapter["begehung"](z, "Kontrolle", paket, leser, medium.ERGEBNIS, medium.LESER)
                self.assertEqual(r["ergebnis"],ergebnis)
                self.assertEqual(lokal.call_count,1)
                messages = funktionen["ziel"].call_args.args[2]["messages"]
                self.assertEqual(messages[1]["content"][0]["input_audio"]["format"],"wav")
                self.assertEqual(messages[-1]["content"][0]["type"],"image_url")
        with self.assertRaises(adapter["Verbindungsfehler"]):
            adapter["teile"](dict(z,ton=False), paket)
        with self.assertRaises(medium.Fehler):
            leser.ausschnitt(dict(args,bis=11.))
        with self.assertRaises(adapter["Verbindungsfehler"]):
            adapter["teile"](z, [dict(type="image",url="https://invalid.example/bild.jpg")])

if __name__ == "__main__":
    unittest.main()
