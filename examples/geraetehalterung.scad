// Gerätehalterung - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/geraetehalterung.scad>

/* [Gerät] */
// Breite des Geräts in mm
geraet_breite = 100; // [10:0.5:300]
// Höhe des Geräts in mm
geraet_hoehe = 30; // [5:0.5:200]
// Zusätzliches Spiel je Seite in mm
spiel = 0.5; // [0:0.1:5]

/* [Halterung] */
// Wie weit das Gerät umschlossen wird, in mm
tiefe = 60; // [15:1:245]
// Wandstärke in mm
wandstaerke = 3; // [2:0.1:12]
// Breite der Befestigungslaschen in mm
laschen_breite = 18; // [10:0.5:60]
// Dicke der Befestigungslaschen in mm
laschen_dicke = 5; // [2:0.1:15]
// Verstärkung in der Ecke zwischen Wand und Lasche in mm
verstaerkung = 3; // [0:0.5:20]

/* [Kabel und Lüftung] */
// Breite der Kabelöffnung in der Rückwand in mm (0 = keine)
kabel_breite = 30; // [0:1:280]
// Höhe der Kabelöffnung ab der Tischplatte in mm
kabel_hoehe = 15; // [0:1:200]
// Anzahl der Lüftungsschlitze im Boden
lueftungsschlitze = 5; // [0:1:30]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben je Lasche
schrauben_je_seite = 2; // [1:1:6]
// Senkung für Senkkopfschrauben
senkung = true;

geraetehalterung(
    geraet_breite = geraet_breite,
    geraet_hoehe = geraet_hoehe,
    spiel = spiel,
    tiefe = tiefe,
    wandstaerke = wandstaerke,
    laschen_breite = laschen_breite,
    laschen_dicke = laschen_dicke,
    verstaerkung = verstaerkung,
    kabel_breite = kabel_breite,
    kabel_hoehe = kabel_hoehe,
    lueftungsschlitze = lueftungsschlitze,
    schraube_d = schraube_d,
    schrauben_je_seite = schrauben_je_seite,
    senkung = senkung
);
