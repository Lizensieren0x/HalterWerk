// L-Winkel mit optionaler Seitenwange und Langlöchern.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: auf der Seite liegend wie ausgegeben, ohne Stützstrukturen.
include <halterwerk/_gemeinsam.scad>

/* [Form] */
// Länge des ersten Schenkels in mm
schenkel_a = 50; // [15:0.5:250]
// Länge des zweiten Schenkels in mm
schenkel_b = 50; // [15:0.5:250]
// Breite des Winkels (Druckhöhe) in mm
breite = 30; // [12:0.5:200]
// Wandstärke in mm
wandstaerke = 5; // [2:0.1:15]
// Verstärkung in der Innenecke in mm
verstaerkung = 6; // [0:0.5:40]
// Geschlossene Seitenwange als Versteifung
seitenwange = false;

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben in Schenkel A
loecher_a = 2; // [0:1:6]
// Schrauben in Schenkel B
loecher_b = 2; // [0:1:6]
// Länge der Langlöcher in mm (0 = runde Löcher)
langloch = 0; // [0:0.5:30]
// Senkung für Senkkopfschrauben
senkung = true;

module l_winkel(schenkel_a = 50, schenkel_b = 50, breite = 30, wandstaerke = 5, verstaerkung = 6, seitenwange = false,
                schraube_d = 4, loecher_a = 2, loecher_b = 2, langloch = 0, senkung = true) {
    frei_a = schenkel_a - wandstaerke - verstaerkung;
    frei_b = schenkel_b - wandstaerke - verstaerkung;
    wange = seitenwange ? wandstaerke : 0;
    bedarf = hw_kopf_d(schraube_d) + 4 + langloch;
    hw_pruefe_senkung(schraube_d, wandstaerke, senkung);
    hw_pruefe_lasche(breite - wange, schraube_d);
    assert(verstaerkung < min(schenkel_a, schenkel_b) - wandstaerke, "Die Verstärkung ist größer als der kürzere Schenkel.");
    assert(loecher_a == 0 || frei_a / loecher_a >= bedarf, str("Schenkel A ist zu kurz für ", loecher_a, " Schrauben."));
    assert(loecher_b == 0 || frei_b / loecher_b >= bedarf, str("Schenkel B ist zu kurz für ", loecher_b, " Schrauben."));
    echo(HW_ERWARTET = [schenkel_a, schenkel_b, breite]);
    echo(HW_DURCHBRUECHE = loecher_a + loecher_b);
    difference() {
        union() {
            linear_extrude(breite) {
                rect([schenkel_a, wandstaerke], anchor = FRONT + LEFT);
                rect([wandstaerke, schenkel_b], anchor = FRONT + LEFT);
                if (verstaerkung > 0) translate([wandstaerke, wandstaerke])
                    polygon([[-HW_EPS, -HW_EPS], [verstaerkung, -HW_EPS], [verstaerkung, 0], [0, verstaerkung], [-HW_EPS, verstaerkung]]);
            }
            // Die Schräge endet in der Mitte der Stirnseiten. Genau auf der Innenkante entstünden entartete Dreiecke.
            if (seitenwange) linear_extrude(wandstaerke)
                polygon([[0, 0], [schenkel_a, 0], [schenkel_a, wandstaerke / 2], [wandstaerke / 2, schenkel_b], [0, schenkel_b]]);
        }
        // Köpfe liegen innen, damit die Außenseiten plan anliegen
        if (loecher_a > 0) for (p = hw_positionen(frei_a, loecher_a))
            translate([wandstaerke + verstaerkung + p, wandstaerke, wange + (breite - wange) / 2])
                xrot(90) hw_schraubloch(schraube_d, wandstaerke, senkung, langloch);
        if (loecher_b > 0) for (p = hw_positionen(frei_b, loecher_b))
            translate([wandstaerke, wandstaerke + verstaerkung + p, wange + (breite - wange) / 2])
                zrot(90) xrot(-90) hw_schraubloch(schraube_d, wandstaerke, senkung, langloch);
    }
}

l_winkel(schenkel_a, schenkel_b, breite, wandstaerke, verstaerkung, seitenwange, schraube_d,
         loecher_a, loecher_b, langloch, senkung);