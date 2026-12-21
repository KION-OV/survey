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

if __name__ == "__main__":
    unittest.main()
