# Schraubenrechner

Der Rechner (`app/core/src/schrauben.rs`) empfiehlt Senkkopf-Holzschrauben für Halterungen unter Tischplatten. Er ist eine vorsichtige Orientierung und **kein statischer Nachweis**.

## Rechenweg

1. **Nicht durchstoßen:** Zwischen Schraubenspitze und Plattenoberseite bleiben mindestens 15 % der Plattendicke, nie weniger als 3 mm. Gewählt wird die längste gängige Länge, die das einhält.
2. **Kopf:** Die Lasche muss mindestens `d/2 + 1 mm` dick sein, damit ein Senkkopf hineinpasst.
3. **Einschraubtiefe:** mindestens `2,5 × d`, sonst wird der Durchmesser verworfen.
4. **Last:** Gewicht × 9,81, verteilt auf nur die Hälfte der Schrauben.
5. **Richtwert je Schraube:** `f × d × (Tiefe − d) / 10`. Die Spitze zählt nicht mit, der Sicherheitsfaktor ist 10.

| Werkstoff | f in N/mm² | Vorbohren |
|---|---|---|
| Spanplatte | 5 | 0,65 × d |
| MDF | 6 | 0,70 × d |
| Sperrholz | 8 | 0,65 × d |
| Weichholz | 9 | 0,60 × d |
| Hartholz | 12 | 0,75 × d |

Bohrdurchmesser werden auf 0,5 mm gerundet. Die Werte für `f` sind eigene, bewusst niedrige Annahmen. Sie wurden nicht durch Versuche mit diesen Modellen bestätigt und stammen nicht aus einer Norm.

## Was der Rechner nicht weiß

Zustand der Platte, Hebelwirkung, Stöße, Zug am Kabel, Schwingungen, ausgerissene Löcher und die Festigkeit des gedruckten Teils. Glas, Stein, Metall und Wabenplatten werden nicht unterstützt. Über 25 kg verweigert der Rechner die Auskunft.
