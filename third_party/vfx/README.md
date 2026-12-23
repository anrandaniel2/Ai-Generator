# Particle effects

`library/vfx.json` holds the settings of particle emitters, beams and lights, no pictures. It
is written by `tools/make-vfx.py` from three sources:

- [roblox-vfx-animation](https://github.com/KanzeroG/roblox-vfx-animation) by KanzeroG, commit
  `e4c2743f44f079d11f43bf839d8dfd4d4e317644`, MIT: `roblox-vfx-animation.LICENSE`.
- [steal-a-template](https://github.com/imafreakandyalldontknowit67/steal-a-template), commit
  `9088ddec03d0c9ae6f55fd2953e8b7e971119413`, MIT: `steal-a-template.LICENSE`. Its authors
  license it as far as they hold the rights.
- Effects made for this app, which use sprites of the
  [Kenney particle pack](https://kenney.nl/assets/particle-pack) (CC0), downloaded from
  [kenney-particle-pack](https://github.com/Calinou/kenney-particle-pack) when they are used.

Changed: only the emitters, beams and lights were kept, some were left out, and all were named
and sorted. Their textures stay with Roblox and are downloaded from there.
