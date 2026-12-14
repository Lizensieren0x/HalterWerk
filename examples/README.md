# Beispiele

Je Modul eine `.scad`-Datei und das daraus erzeugte, geprüfte STL mit den Standardwerten. Neu erzeugen:

```
cargo run -p halterwerk-core --example beispiele
```

Zum Öffnen der `.scad`-Dateien in OpenSCAD muss der Ordner `scad-lib` in der Umgebungsvariable `OPENSCADPATH` stehen. Alternativ die Dateien direkt in `scad-lib/halterwerk` öffnen; sie enthalten die Customizer-Regler.
