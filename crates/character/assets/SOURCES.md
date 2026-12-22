# Sources of the character data

`body.bin` comes from MakeHuman data. `tools/bake.py` makes it.

- Source: https://github.com/makehumancommunity/makehuman
- Commit: `a8bc2d54ff0ac92e78ff71431b1023eda42bf482`
- Licence: CC0 1.0. See `LICENSE.md`, section C, and `LICENSE.ASSETS.md` in the source.
- Each used file also says CC0 in its header, if it has a header.

| Data | Use |
|---|---|
| `3dobjs/base.obj` | Body, eyes, lashes, and the shapes that become clothes |
| `targets/` | The shapes for the sliders |
| `rigs/` | Bones and weights |

MakeHuman source code has the AGPL licence. Do not copy code from it.

## Hair

`hair.bin` and the pictures in `hair/` come from hair for MakeHuman. `tools/bake_hair.py` makes them.

- System assets: https://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip
- Hair pack: https://files.makehumancommunity.org/asset_packs/hair01/hair01_cc0.zip
- Licence: CC0 1.0. The shape file and the point file of each used style say CC0 in their own header.

| Style | Folder | Pack |
|---|---|---|
| Combed back | `short04` | System assets |
| Quiff | `short01` | System assets |
| Short | `short02` | System assets |
| Side part | `short03` | System assets |
| Side bob | `bob02` | System assets |
| Layered bob | `bob01` | System assets |
| Bob | `toigo_inverted_bob` | Hair pack |
| Bob with fringe | `toigo_blunt_bob_with_bangs` | Hair pack |
| Curled bob | `toigo_curled_under_bob_with_bangs` | Hair pack |
| Shoulder length, Long, Long waves | `long01` | System assets |
| Ponytail | `ponytail01` | System assets |
| Braid | `braid01` | System assets |

Do not use other styles from the hair pack before you read each file.
Some files in it say AGPL or CC BY, but the list of the pack says CC0. The script stops at such a file.

We made all other parts: the afro, beards, pictures, colours, fabrics, soles, poses and code.

## Make the file again

This needs Python 3, numpy and Pillow.

```
python3 tools/bake.py <makehuman>/makehuman/data assets/body.bin
python3 tools/bake_hair.py <makehuman>/makehuman/data <system assets>.zip <hair pack>.zip assets
```
