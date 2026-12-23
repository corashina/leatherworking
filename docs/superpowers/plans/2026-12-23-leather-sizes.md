# Real leather sizes and amounts

Goal: the player learns how much leather an item needs in real life.

## In the game

1. The leather screen shows the amount of leather. Its buttons "Plan the leather" and "Cutting list" open the page `Place::Plan`.
2. The page shows the cutting list: each piece with its size and its area.
3. It adds the waste and gives the leather to buy.
4. The player selects a sheet from the sizes of the shop. The page does not tell the answer first.
5. The page draws the sheet with all pieces to scale. It tells if they fit, and if a different size costs less.
6. One button buys the sheet and the missing tools. Then the same page starts the item.
7. In the layout step, the bench shows the size of the sheet and of each pattern.
8. The result tells what to buy at home.

The setting "Sizes" selects centimetres or inches. Centimetres are the default.

## Code

| File | Work |
|---|---|
| `leather_data/src/amount.rs` | `Job::amount()`: pieces, areas, waste, thickness |
| `game_ui/src/units.rs` | Writes lengths, areas and thicknesses in the units of the player |
| `game_ui/src/amount.rs` | Data for the screens |
| `game_ui/src/screens/plan.rs` | The page |
| `game_ui/src/measure.rs` | The size lines on the bench |
| `app/src/plan.rs` | Fills the page and draws the picture to scale |
| `app/src/measure.rs` | Fills the size lines and the line on the result |

Without the shop, the page shows the sizes only.

## Rules

- A player must always be able to get leather. A large item can use more than one sheet.
- The page buys the grade of the customer or of the selected leather, if the coins are sufficient. If not, it buys standard grade.
- All data stays in mm. Only the screens change the units.

## Facts and sources

| Fact | Source |
|---|---|
| About 15% of the leather becomes waste | [Weaver Leather Supply](https://www.weaverleathersupply.com/pages/no-more-guesswork-a-maker-s-guide-to-pricing-leather-goods) |
| A full skin needs 15 to 25% more | [United Leather](https://unitedleather.com/blog/hide-size-guide) |
| Side: 21 to 26 sq ft. Small skins: 3 to 7 sq ft | [Tandy Leather](https://tandyleather.com/blogs/tandy-blog/leather-cuts-and-their-sizes) |
| Square panel 12 x 12 in, long panel 12 x 24 in | [Weaver](https://weaverleathersupply.com/products/weaver-select-veg-tan-leather-panel), [Tandy](https://tandyleather.com/products/veg-tan-craft-cuts) |
| Large panel 40 x 60 cm | [Modulor](https://modulor.de/en/leather-cutting.html) |
| Deerskin: 8 to 12 sq ft | [Tandy Leather](https://tandyleather.com/products/selection-north-american-deerskin) |
| Ostrich: 15 to 17 sq ft | [Springfield Leather](https://springfieldleather.com/products/ostrich-hides) |
| Shell cordovan: 1 to 2 sq ft for each shell | [Eiken](https://eikenshop.com/blogs/leather-guide/shell-cordovan) |

1 sq ft is 9.29 dm². 1 oz of thickness is 0.4 mm.

A real skin has no straight edges. A sheet in the game is the useful rectangle of it.
We found no source for the size of a carpincho skin.
