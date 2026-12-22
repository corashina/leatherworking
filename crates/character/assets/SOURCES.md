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

We made all other parts: pictures, colours, fabrics, soles, poses and code.

## Make the file again

This needs Python 3 and numpy.

```
python3 tools/bake.py <makehuman>/makehuman/data assets/body.bin
```
