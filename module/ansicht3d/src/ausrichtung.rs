//! An die Geometrie angepasster erster Blick für eine Wand, Reihe oder Achse.
//! SPDX-License-Identifier: AGPL-3.0-only
use super::*;

impl Szene<'_> {
    /// Horizontale Hauptrichtung aus der Streuung der Punkte. Gültig für beide
    /// Y-Konventionen. Keine Fläche, kein Tragverhalten wird daraus abgeleitet.
    fn hauptrichtung(&self, gruppe: Option<&str>) -> Option<(f32, f32, f32)> {
        let passend = |id| gruppe.is_none_or(|g| self.obj.gruppe_fuer(id) == Some(g));
        let p = self
            .flaechen
            .iter()
            .filter(|x| passend(x.2))
            .flat_map(|x| x.0)
            .chain(
                self.linien
                    .iter()
                    .filter(|x| passend(x.2))
                    .flat_map(|x| x.0),
            )
            .chain(self.marken.iter().filter(|x| passend(x.id)).map(|x| x.p))
            .map(|v| self.herkunft.punkt(minus(v, self.mitte)));
        // Mittelwert und zentrierte Streusummen nach Welford fortschreiben.
        // Für die Richtung kürzt sich der gemeinsame Divisor der Kovarianz
        // heraus. Damit genügt ein Durchlauf ohne weitere Punktkopie.
        let (mut n, mut x, mut y, mut xx, mut xy, mut yy) = (0., 0., 0., 0., 0., 0.);
        for [a, b, _] in p.clone() {
            n += 1.;
            let (dx, dy) = (a - x, b - y);
            x += dx / n;
            y += dy / n;
            xx += dx * (a - x);
            xy += dx * (b - y);
            yy += dy * (b - y);
        }
        // Der Abstand der beiden Eigenwerte muss über 5 % ihrer Summe liegen.
        // Bei fast gleicher Streuung könnte sonst schon ein zusätzlicher Punkt
        // die Startansicht eines annähernd quadratischen Modells stark drehen.
        if n < 2. || (xx - yy).hypot(2. * xy) <= (xx + yy) * 0.05 {
            return None;
        }
        // Die Diagonalisierung der symmetrischen 2×2-Streumatrix
        // liefert den doppelten Winkel der Hauptachse. Bei fast gleichen
        // Eigenwerten wäre die Richtung instabil, daher die Schranke oben.
        // Die Hauptachse ist nur bis auf 180 Grad bestimmt. Der doppelte
        // Winkel erlaubt atan2 auch für eine senkrechte Achse.
        let winkel = (2. * xy).atan2(xx - yy) * 0.5;
        let (s, c) = winkel.sin_cos();
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for [a, b, h] in p {
            for (j, w) in [c * a + s * b, -s * a + c * b, h].into_iter().enumerate() {
                min[j] = min[j].min(w);
                max[j] = max[j].max(w);
            }
        }
        let [l, b, h] = minus(max, min);
        if !l.is_finite() || l < 1e-6 || b >= 0.9 * l {
            return None;
        }
        Some((winkel as f32, (b / l) as f32, (h / l) as f32))
    }
}
impl Blick {
    /// Nur einmal beim Öffnen, bevor eine Person ihre Kamera festlegt. Die
    /// gewählte Perspektive bleibt bei Filterwechsel und Bearbeitung erhalten.
    pub fn startwinkel(&mut self, z: &Szene<'_>) {
        if *self != Self::default() {
            return;
        }
        let Some((winkel, breite, hoehe)) = z.hauptrichtung(None) else {
            return;
        };
        if breite < 0.27 && hoehe < 3. && (self.yaw + winkel).cos().abs() < 0.78 {
            // Leicht schräg, damit beide Lagen und die Dicke sichtbar bleiben.
            self.yaw = -winkel
                + if winkel.is_sign_negative() {
                    -0.25
                } else {
                    0.25
                };
            self.pitch = if hoehe > 0.24 { 0.22 } else { 0.40 };
        }
    }

    /// Blick senkrecht zur horizontalen Hauptachse, ohne Zoom oder Auswahl
    /// eigenständig zu ändern. Bei fehlender eindeutiger Achse bleibt die Kamera.
    pub fn breitseite(&mut self, z: &Szene<'_>, gruppe: Option<&str>) -> bool {
        let Some((winkel, _, _)) = z.hauptrichtung(gruppe) else {
            return false;
        };
        self.yaw = -winkel;
        self.pitch = 0.;
        true
    }
}
