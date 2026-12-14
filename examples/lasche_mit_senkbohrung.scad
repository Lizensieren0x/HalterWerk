// Lasche mit Senkbohrung - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/lasche_mit_senkbohrung.scad>

/* [Form] */
// Länge in mm
laenge = 60; // [12:0.5:250]
// Breite in mm
breite = 20; // [9:0.5:150]
// Dicke in mm
dicke = 5; // [1.6:0.1:20]
// Eckenradius in mm
eckenradius = 4; // [0:0.5:30]
// Fase an der Oberkante in mm
fase = 0.6; // [0:0.1:3]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Anzahl der Bohrungen
bohrungen = 2; // [1:1:10]
// Länge der Langlöcher in mm (0 = runde Löcher)
langloch = 0; // [0:0.5:60]
// Senkung für Senkkopfschrauben
senkung = true;

lasche_mit_senkbohrung(
    laenge = laenge,
    breite = breite,
    dicke = dicke,
    eckenradius = eckenradius,
    fase = fase,
    schraube_d = schraube_d,
    bohrungen = bohrungen,
    langloch = langloch,
    senkung = senkung
);
