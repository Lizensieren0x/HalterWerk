// Halterwerk - gemeinsame Bausteine. Alle Maße in Millimetern.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
include <BOSL2/std.scad>

HW_EPS = 0.01;

// Kopfdurchmesser einer 90-Grad-Senkkopfschraube (Kopf = 2 x Nenndurchmesser).
function hw_kopf_d(schraube_d) = 2 * schraube_d;

// Durchgangsloch: Nenndurchmesser plus Spiel für den FDM-Druck.
function hw_loch_d(schraube_d) = schraube_d + 0.5;

// Tiefe, die der Senkkopf im Material braucht.
function hw_senk_tiefe(schraube_d) = (hw_kopf_d(schraube_d) + 0.4 - hw_loch_d(schraube_d)) / 2;

// n gleichmäßig verteilte Positionen auf [0, laenge], mit halbem Raster als Rand.
function hw_positionen(laenge, n) = [for (i = [0:1:n - 1]) laenge * (i + 0.5) / n];

// Bohrung entlang +Z, Schraubenkopf-Seite bei z=0, Material bis z=dicke.
// langloch > 0 verlängert die Bohrung in X-Richtung.
module hw_schraubloch(schraube_d, dicke, senkung = true, langloch = 0) {
    rl = hw_loch_d(schraube_d) / 2;
    rk = senkung ? hw_kopf_d(schraube_d) / 2 + 0.2 : rl;
    tiefe = hw_senk_tiefe(schraube_d);
    werkzeug = senkung ? 20 : 1;   // Freiraum für Kopf und Werkzeug vor der Auflagefläche
    if (langloch <= 0) {
        // Ein einziger Rotationskörper hält die CSG-Berechnung schnell.
        rotate_extrude($fn = 32) polygon(senkung
            ? [[0, -werkzeug], [rk, -werkzeug], [rk, 0], [rl, tiefe], [rl, dicke + 1], [0, dicke + 1]]
            : [[0, -werkzeug], [rl, -werkzeug], [rl, dicke + 1], [0, dicke + 1]]);
    } else {
        hull() xcopies(langloch) down(1) cyl(r = rl, h = dicke + 2, anchor = BOTTOM, $fn = 32);
        if (senkung) hull() xcopies(langloch) rotate_extrude($fn = 32)
            polygon([[0, -werkzeug], [rk, -werkzeug], [rk, 0], [rl, tiefe], [0, tiefe]]);
    }
}
// Gemeinsame Prüfung: passt der Senkkopf in das Material?
module hw_pruefe_senkung(schraube_d, dicke, senkung) {
    assert(!senkung || dicke >= hw_senk_tiefe(schraube_d) + 1,
        str("Das Material ist mit ", dicke, " mm zu dünn für den Senkkopf einer ", schraube_d,
            "-mm-Schraube. Mindestens ", hw_senk_tiefe(schraube_d) + 1, " mm nötig."));
}

module hw_pruefe_lasche(breite, schraube_d) {
    assert(breite >= hw_kopf_d(schraube_d) + 4,
        str("Die Lasche ist mit ", breite, " mm zu schmal für eine ", schraube_d,
            "-mm-Schraube. Mindestens ", hw_kopf_d(schraube_d) + 4, " mm nötig."));
}

module hw_pruefe_lochabstand(laenge, n, schraube_d) {
    assert(laenge / n >= hw_kopf_d(schraube_d) + 4,
        str("Für ", n, " Schrauben je Reihe muss das Teil mindestens ",
            n * (hw_kopf_d(schraube_d) + 4), " mm lang sein."));
}

// Hutprofil (U mit Laschen): Tischfläche bei y=0, Öffnung nach +Y.
// Wird liegend gedruckt, dadurch entstehen weder Überhänge noch Layer quer zur Last.
// Der Innenradius ist durch das Spiel begrenzt: Bis 3,4 x Spiel bleibt Platz für scharfkantige Gegenstände.
module hw_hutprofil(ib, ih, wand, lasche, laschen_dicke, kehle, spiel) {
    r_innen = min(2, 3.4 * spiel, ib / 4, ih / 4);
    difference() {
        union() {
            rect([ib + 2 * wand, ih + wand], rounding = [0, 0, r_innen + wand, r_innen + wand], anchor = BACK, $fn = 48);
            rect([ib + 2 * wand + 2 * lasche, laschen_dicke], anchor = BACK);
            if (kehle > 0) for (s = [-1, 1])
                translate([s * (ib / 2 + wand), -laschen_dicke])
                    polygon([[-s * HW_EPS, HW_EPS], [s * kehle, HW_EPS], [s * kehle, 0], [0, -kehle], [-s * HW_EPS, -kehle]]);
        }
        back(1) rect([ib, ih + 1], rounding = [0, 0, r_innen, r_innen], anchor = BACK, $fn = 48);
    }
}

// Bohrungen in beiden Laschen eines Hutprofils.
module hw_laschenbohrungen(ib, wand, lasche, laschen_dicke, tiefe, schraube_d, n, senkung, kehle) {
    for (s = [-1, 1], z = hw_positionen(tiefe, n))
        translate([s * (ib / 2 + wand + kehle + (lasche - kehle) / 2), -laschen_dicke, z])
            xrot(-90) hw_schraubloch(schraube_d, laschen_dicke, senkung);
}