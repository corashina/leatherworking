# Leatherworking game: design

Date: 2026-12-22. Status: waiting for approval. Nothing is built yet.

Marks in this document:
- **[Decided]**: the project owner decided this.
- **[Proposal]**: Claude decided this. Change it if you do not agree.

## 1. Purpose

The game lets a beginner practise leatherwork in a web browser. The player learns the tools, the leathers and the correct order of work. The player has very little leatherwork experience. The game must also be fun and calm.

**The game loop [Decided]:** make an item → sell it, or keep it and wear it → buy better tools and leather → make a harder item.

## 2. Goals and limits

**Goals**
- The player does each action by hand. Mistakes stay visible in the finished item. [Decided]
- The leather, the tools and the actions look extremely detailed at close range. [Decided]
- The steps are true to real leatherwork. A player can use the same order at a real bench. [Decided]
- Items go from small and simple to large and complex. [Decided]
- The sale price depends on how well the item is made. [Decided]

**Not in the game**
- No timer. No failure screen. [Decided]
- No first-person view. The camera floats around the bench. [Decided]
- No visible hands. Tools move alone. [Decided]
- No phones at first. No languages other than English at first. [Decided]
- No accounts and no online play. [Proposal]
- No customer orders at first. The shop buys each item immediately. [Proposal]
- No free pattern design at first. It can be added later. [Decided]

**The game fails its purpose if**
- the leather looks like plastic,
- a step teaches something false,
- the work becomes a sequence of clicks,
- the player gets stuck without money.

## 3. Constraints

- The game is in Rust and runs in a desktop browser. [Decided]
- All project files are in one project folder on the owner's PC. [Decided]
- The first target is one Windows PC: RTX 4070 Ti, 16 threads, 2560 x 1440. WebGPU works on it (measured).
- Speed target: 60 frames per second at 2560 x 1440 in current Chrome or Edge. [Proposal]
- WebGPU is necessary. If the browser does not have it, the page shows a clear message. [Proposal]
- We spend no money on models, textures or sounds. Use only CC0 files or files we make. [Decided]
- The game runs only on this PC first. The owner must approve before it goes online. [Decided]
- The code repository is public. Agents push code to it, but do not host the game. [Proposal]
- Do not put personal details in the repository.
- Follow the writing rules in `AGENTS.md`: be brief, use simple words, and write short sentences.

## 4. Approaches

| Approach | Gain | Cost |
|---|---|---|
| **Bevy, set patterns, real marks (chosen)** | Most work goes into detail and tool feel | The player cannot design shapes at first |
| Bevy, fully free leather | The player can cut any shape | Odd cuts can make an item that cannot be assembled |
| Our own graphics engine | Full control of the look | Camera, light and shadows must be written first |

The owner chose the first approach. It teaches real steps and puts the effort into detail.

## 5. Build order

[Decided] The game has three stages. The player can use the game after each stage.

**Stage 0: proof.** One piece of veg-tan leather in the browser, with one real cut, one row of holes and one row of stitches. It proves the look and the speed. The owner looks at it before more work starts. [Decided]

How we judge the look: [Proposal]
- Put the sample next to three real photos of undyed veg-tan leather, in the same light.
- The nearest view shows 5 cm of leather across the full screen.
- Correct the sample up to three times. If it still looks wrong, we discuss a different method.

**Stage 1: craft.** Three items: key fob, card holder, folding wallet. Three leathers. 24 tools. Scores, sounds, help, initials, photo and shelf. Everything is available, because there is no shop yet.

**Stage 2: shop.** Money, sales, tool levels, leather stock, unlocks and practice mode. Item tiers 1 to 3 become complete.

**Stage 3: character.** The customization screen and worn items. Then tiers 4 to 6: bags, belts with detail, and clothes. Add these in small groups.

## 6. How the leather works

- Each item has a set of pattern pieces. Each piece is a flat sheet with a real thickness.
- The game records what the player does: the cut path, each hole, each stitch, each hit, dye and glue.
- These records are the truth. The picture and the score both come from them.
- The save file stores the records, not pictures. This keeps it small.
- The cut follows the path of the hand, but it does not copy a tremble. Each edge is a clean line, also at the corners. The largest error is 1.5 mm. An error still costs quality.
- Each piece has live surface maps for depth, colour, wetness and shine. Tools change these maps.
- Folding uses set movements with a real bend at the fold. There is no free cloth simulation on the bench. [Proposal]
- The leather reacts by type. Veg-tan darkens when wet. Pull-up becomes lighter where it bends. Carpincho has a soft nap and pores in groups.
- Cut edges show the fibre layers until the player finishes them.

## 7. The steps

**Controls [Proposal]**

| Action | Control |
|---|---|
| Use a tool | Hold the left button and move the mouse |
| Turn the tool | A and D keys |
| Hit with the mallet | Hold to lift, release to hit. A longer hold gives more force |
| Pull a stitch tight | Move the thread outward. Stop when the thread is tight, not too tight |
| Turn the camera | Hold the right button |
| Zoom | Mouse wheel |

The camera moves to a good view at each step. The player can change it. The game keeps the tool on the leather surface. Mouse speed and path set the rest of the result.

**Order of work [Proposal]**
- The game sets the order of the steps. A tool that is too early does not work, and the game says why in one line.
- The player can skip stamping, dye and skiving. The result is visible in the item.
- The player can go back to an earlier step until the piece is glued.

**Time for one careful item [Proposal]:** key fob 5 minutes, card holder 15 minutes, wallet 30 minutes, large items up to 60 minutes. The game saves after each action, so the player can stop at any time.

| Step | What the player does | What the game measures | What a mistake looks like |
|---|---|---|---|
| Choose leather | Put the pattern on the hide | Flaws avoided, waste | A scar on the front |
| Mark | Trace the pattern with a scratch awl | Distance from the pattern | A wrong line |
| Cut | Pull the knife along the line at a steady speed | Distance, speed, number of passes | A wavy or torn edge |
| Skive | Push the knife in even strokes to make an edge thin | Even thickness | A thick seam or a hole |
| Wet and stamp | Wet the leather, place the stamp, hit it | Wetness, angle, force | A weak or double mark |
| Dye and finish | Move the dauber in even strokes | Even cover | Dark spots and lines |
| Glue | Put a thin layer near the edge, wait, press | Cover, position | Glue on the front, a gap |
| Fold | Bend on the line, press with the bone folder | Position, pressure | A crooked fold |
| Mark the stitch line | Pull the wing divider along the edge | Constant distance | A line that moves |
| Punch holes | Place the chisel on the line, hit it with the mallet | Position, angle, force | Uneven or half-open holes |
| Stitch | Put two needles through each hole, then pull | Same needle order, same tension | Loose or slanted stitches |
| Secure the thread | Stitch back two holes, cut the ends | Number of back stitches | An open or long end |
| Sand | Move the sanding stick along the glued edge | Level layers | Visible steps between layers |
| Bevel | Push the beveler along the edge | Position, speed | A flat or cut edge |
| Finish the edge | Burnish, paint or fold, by leather type | Heat, cover, number of layers | A rough or cracked edge |
| Set hardware | Place the part, hit the setter | Position, force | A loose or bent rivet |

Later tiers add these steps: add a lining, set a zip, join a side panel, shape wet leather, braid, turn an item inside out, and shape leather on a boot last. The leather knowledge agent describes each one before it is built.

- "Wait" steps are short. The game moves the clock forward. [Proposal]
- After five good stitches in a row, the player can finish the row automatically. The result uses the quality of the player's own stitches. [Decided, number is a proposal]
- The same rule applies to holes in a long row. [Proposal]
- The player can remake one piece. This uses more leather. [Proposal]
- Leather type changes the steps. Chrome-tanned leather cannot be stamped. Soft leather gets a painted or folded edge, not a burnished edge.
- Each item has a list of suitable leathers. The player cannot start with an unsuitable leather, and the game says why. [Proposal]
- Soft leather gets a thin veg-tan layer inside for strength. Thus all three stage 1 items work in all three leathers. [Proposal]

**Order for the folding wallet:** choose leather, mark, cut, skive the pocket edges, stamp initials, dye or finish, finish the pocket top edges, glue pockets, glue the body, mark the stitch line, punch, stitch, secure the thread, sand, bevel, finish the outer edge, fold.

**Order for carpincho:** the same, but the thin edges are folded over and glued before the body is glued. Folded edges are not sanded or beveled.

**Folding wallet:** one outer body, one cash pocket lining, two pocket panels with two card slots each. The inner part is a little narrower than the outer body, so the wallet can fold.

**Initials:** the player selects one to three letters. On leather that cannot be stamped, the letters go on a small veg-tan patch. [Proposal]

## 8. Help [Decided]

- Help is available only when the player asks for it. This also applies to the first item.
- The screen always shows the name of the step and the tool. A Help button is always visible.
- Help shows three things: what to do, why it matters, and a short movement example.
- A tool book gives the name, purpose and real use of each tool and leather. [Proposal]

## 9. Score and price

Each step gives a value from 0 to 100. The item quality is a weighted average. [Proposal]

| Part | Weight |
|---|---|
| Stitches and thread ends | 30 |
| Marks, cuts and skiving | 20 |
| Edges | 20 |
| Holes | 15 |
| Glue, folds and hardware | 10 |
| Surface: dye, stamp, flaws | 5 |

If an item does not use a part, its weight is shared between the other parts.

The result screen shows the item, its quality, what went well, and one thing to practise. The player can turn the item and see each mistake.

**Price = item base price x leather factor x quality factor.** [Proposal]
- Quality factor: 0.3 at quality 0, 1.0 at quality 70, 1.5 at quality 100.
- All numbers are in data files, so we can tune them after play tests.

## 10. Shop and unlocks (stage 2)

- The player starts with basic tools and 50 coins. [Proposal]
- Basic leather scraps are always free. They are large enough for a key fob. The player can never get stuck. [Decided]
- A new item tier unlocks after two items of the tier before it at quality 60 or more. [Proposal]
- Tools and leathers are bought with coins. Better leather is sold by piece, in three grades. A higher grade has fewer flaws. [Proposal]
- Tools have three levels: basic, good, master. A better tool makes clean work easier. Player skill still sets most of the price. [Decided, number of levels is a proposal]
- Tool level gives at most 15 quality points of help. [Proposal]
- A sold item leaves the shelf. A button on the shelf opens the list of sold items, with photo, buyer and price. [Decided]
- Practice mode has everything unlocked and no money. Practice items cannot be sold or worn. [Decided, last sentence is a proposal]

## 11. Leathers

Three leathers are in stage 1. The others come in stages 2 and 3. Thickness values are working values. The leather knowledge agent must check each row with a source before it goes into the game.

| # | Leather | Tan | Work thickness | Stamp | Edge | Tier |
|---|---|---|---|---|---|---|
| 1 | **Smooth veg-tan cowhide (stage 1)** | Vegetable | 1.0 to 3.0 mm | Yes | Burnish | 1 |
| 2 | **Waxy pull-up cowhide (stage 1)** | Combination | 1.2 to 2.0 mm | Weak | Burnish or paint | 1 |
| 3 | **Carpincho (stage 1)** | Check | Thin | No | Fold or paint | 1 |
| 4 | Pebbled cowhide | Chrome | 1.2 to 1.6 mm | No | Paint | 2 |
| 5 | Suede split | Chrome | 1.0 to 1.4 mm | No | Raw or fold | 2 |
| 6 | Nubuck | Chrome | 1.2 to 1.6 mm | No | Paint | 2 |
| 7 | Goatskin (chevre) | Varies | 0.8 to 1.2 mm | Weak | Fold or paint | 2 |
| 8 | Embossed cowhide | Varies | 1.2 to 1.6 mm | No | Paint | 2 |
| 9 | Calfskin | Varies | 0.8 to 1.4 mm | Varies | Fold or paint | 3 |
| 10 | Water buffalo | Varies | 1.4 to 2.0 mm | Weak | Burnish or paint | 3 |
| 11 | Bridle | Vegetable | 2.5 to 4.0 mm | Weak | Burnish | 3 |
| 12 | Harness | Vegetable | 3.0 to 4.5 mm | Weak | Burnish | 4 |
| 13 | Latigo | Combination | 2.5 to 4.0 mm | No | Burnish | 4 |
| 14 | Hair-on cowhide | Chrome | 2.0 to 3.0 mm | No | Fold or bind | 4 |
| 15 | Rawhide | None | 0.5 to 2.0 mm | No | Raw | 4 |
| 16 | Kangaroo | Varies | 0.6 to 1.0 mm | Varies | Fold | 4 |
| 17 | Deerskin | Varies | 1.0 to 1.4 mm | No | Raw or fold | 5 |
| 18 | Shearling | Chrome | Wool on | No | Raw or bind | 5 |
| 19 | Patent | Chrome | 1.0 to 1.4 mm | No | Paint | 5 |
| 20 | Ostrich | Chrome | 1.0 to 1.4 mm | No | Fold or paint | 5 |
| 21 | Shell cordovan | Vegetable | 1.2 to 2.0 mm | Weak | Burnish | 5 |
| 22 | Lambskin nappa | Chrome | 0.6 to 0.9 mm | No | Fold | 6 |
| 23 | Garment cowhide | Chrome | 0.9 to 1.2 mm | No | Fold | 6 |
| 24 | Sole leather | Vegetable | 4.0 to 5.5 mm | Yes | Burnish | 6 |

## 12. Tools

**Stage 1 (24 tools).** This is more than the dozen we discussed. The three items need all of them to be true to real work.

| Work | Tools |
|---|---|
| Measure and mark | Steel ruler, scratch awl, wing divider |
| Cut | Craft knife, cutting mat, skiving knife |
| Glue and surface | Glue brush, wool dauber, letter stamps, water sponge |
| Punch and join | Stitching chisel (4 mm spacing), mallet, round hole punch, rivet setter, punching board, stone slab |
| Stitch | Stitching pony, two harness needles with 0.6 mm waxed thread, thread scissors |
| Edge | Sanding stick, edge beveler, wood burnisher, edge paint tool, bone folder |

**Later tools (38).**

| Work | Tools |
|---|---|
| Measure and mark | Steel square, thickness gauge, overstitch wheel, stitch groover, pattern weights, silver pen |
| Cut | Round knife, rotary cutter, strap cutter, leather shears, French skiver, splitter, V-gouge, strap end punch, oblong punch |
| Punch | Revolving punch, 3 mm chisel, 5 mm chisel, two-tooth chisel for curves, pricking iron, diamond awl |
| Stitch | Stitching horse, curved needle, lacing needle, thread wax, stitch hammer |
| Decorate | Swivel knife, bevel stamp, basketweave stamp, background stamp, veiner, modelling tool, hot foil tool |
| Edge and assembly | Edge creaser, heated edge iron, snap setter, braiding fid, boot last |

A stitching chisel makes the hole. A pricking iron only marks it, and the diamond awl opens it. The game teaches this difference later.

Thickness of thread and spacing change by item: 0.4 to 0.6 mm thread for wallets, 0.8 to 1.0 mm for belts and bags.

## 13. Items

| Tier | Items | New skill |
|---|---|---|
| 1 | **Key fob**, bookmark, luggage tag, cable wrap | Cut, burnish, rivet |
| 2 | **Card holder**, coin pouch, glasses case, passport cover | Glue, punch, stitch |
| 3 | **Folding wallet**, belt, watch strap, notebook cover, mate cup cover | Skive, fold, layers, curves |
| 4 | Long wallet with zip, clutch, small shoulder bag, knife sheath, braided rawhide key ring, dog collar | Zips, wet shaping, braiding |
| 5 | Tote, purse with flap, satchel, backpack, travel bag | Linings, gussets, handles |
| 6 | Gloves, vest, ankle boots, jacket | Clothes that fit a body |

Bold items are in stage 1. The game has 28 items in total. The mate cup cover and the rawhide key ring come from Argentine tradition. [Decided]

## 14. Character (stage 3)

- One adult character, slightly stylized. The leather items on it look realistic. [Decided]
- The body can be female, male or between. The sliders cover the full range. [Proposal]
- The start point is MakeHuman. Its body, face and clothes files are CC0. [Decided]
- The player can change: [Decided]
  - body: body type, height, weight, muscle, shoulders, chest, waist, hips, legs,
  - face: shape, eyes, brows, nose, mouth, jaw, ears,
  - colour: skin, eyes, hair, freckles, makeup,
  - hair: at least 12 styles, and facial hair,
  - basic fabric clothes: tops, trousers, skirts, dresses, shoes.
- The character always wears at least basic clothes. [Proposal]
- Basic fabric clothes are free. Leather items must be made. [Decided]
- A worn item is the same item the player made. Its marks and mistakes are visible. [Proposal]
- Worn places: head, neck, hands, wrist, waist, shoulder, back, upper body, legs, feet.
- Small items without a worn place go in the hand or on the belt.
- Leather clothes change shape with the body. Each one uses the same body sliders.
- The character stands on a turntable with idle movement and five poses. It does not walk. [Proposal]

## 15. Look, sound and interface

**Look.** One wood bench, soft window light and one warm lamp. The background is out of focus. Fine details: pores, fibres on cut edges, thread twist, wax on thread, light scratches on steel. A photo mode controls focus and light.

**Sound [Decided].** Realistic tool sounds and quiet guitar music, with separate volumes. The sound tells the player about quality. For example, a clean mallet hit sounds solid, and a tilted hit sounds dull. We make sounds in code or use CC0 recordings. All music must be original or CC0.

**Interface.** The tools lie on the bench and the player picks them there. Text is short. The interface agent shows two or three designs, and the owner selects one. [Proposal]

**Access [Proposal].** Text size control, no information by colour alone, and a setting for easier mouse control.

**Save.** The browser saves automatically on this PC. The player can export and import a save file. [Proposal]

## 16. Parts of the program [Proposal]

| Part | Content | Depends on |
|---|---|---|
| `leather_core` | Rules, records, scores, prices. No graphics. | Nothing |
| `leather_data` | Data files for leathers, tools, items, steps and prices | `leather_core` |
| `bench` | Tool control, camera, steps | `leather_core` |
| `leather_render` | Leather material, surface maps, stitches, light | `leather_core` |
| `game_ui` | Screens, help, results | `leather_core` |
| `game_audio` | Sounds and music | `leather_core` |
| `shop` (stage 2) | Money, stock, unlocks | `leather_core` |
| `character` (stage 3) | Body, sliders, worn items | `leather_core`, `leather_render` |
| `app` | Starts the game and joins all parts | All |

- The parts exchange events, not internal data. For example, `bench` sends "hole made", and graphics and audio react.
- `leather_core` runs without a browser, so tests are fast.
- Engine: Bevy 0.20, WebGPU only.

## 17. Specialist agents

[Decided] One agent builds the shared base. Then the specialists work at the same time. Each one owns its own folder.

We found popular skills for most areas. Stars were counted on 2026-12-22.

| Agent | Owns | Skills |
|---|---|---|
| Base | `leather_core`, `app`, the event list | `bevy-ecs` (A), `bevy-wasm-webgpu`, `bevy-core-concepts` (B), superpowers (C) |
| Graphics | `leather_render` | `shader-programming`, `game-visuals`, `performance-optimization` (A), `bevy-pbr-materials`, `bevy-rendering` (B) |
| Gameplay | `bench`, later `shop` | `game-feel`, `input-systems`, `camera-systems`, `save-systems` (A), `bevy-ecs` (A) |
| Interface | `game_ui` | `ui-ux-pro-max` (D), `game-ui-ux` (A), `bevy-ui`, `bevy-a11y` (B) |
| Audio | `game_audio` | `audio-design` (A), sfx-skill and music-skill (E) |
| Leather knowledge | `leather_data`, help text | No popular skill exists. It uses named sources for each fact. |
| Testing | Tests, play tests, screenshots | `web-game-playtest` (A), `bevy-testing` (B), superpowers (C) |
| Character (stage 3) | `character` | `create-game-assets` (A), `bevy-animation` (B) |

- A: [gamedev-skills](https://github.com/gamedev-skills/awesome-gamedev-agent-skills), 17,301 stars.
- B: [bevy-skills](https://github.com/chrisgliddon/bevy-skills), 48 stars. It is not popular, but it is the only full set we found for this Bevy version.
- C: [superpowers](https://github.com/obra/superpowers), 342,204 stars.
- D: [ui-ux-pro-max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill), 166,917 stars.
- E: [sfx-skill](https://github.com/owoevan-dev/sfx-skill), 110 stars, and [music-skill](https://github.com/owoevan-dev/music-skill), 506 stars. Audio skills with many stars are rare.

**Rules for all agents**
- Read each skill before use. Copy a fixed version into the project. Do not run its scripts without a check.
- Follow `AGENTS.md`.
- Only the base agent changes the event list. Other agents ask for a change.
- An agent does not change the folder of another agent.
- The testing agent checks each part in the real browser on this PC before it joins the main version.

## 18. When each stage is complete

- **Stage 0:** the leather sample runs at 60 frames per second on this PC, and the owner accepts the look.
- **Stage 1:** a new player can make all three items in all three leathers. A careful result and a careless result look different and have different scores. A save survives a browser restart.
- **Stage 2:** a player can go from a key fob to a tier 3 item with earned money only. An automatic test shows that the player cannot get stuck.
- **Stage 3:** each worn item fits at the lowest and highest value of each body slider, without the body showing through.

## 19. Risks

| Risk | Action |
|---|---|
| Leather does not look real in a browser | Stage 0 comes before all other work |
| Some Bevy effects can fail in a browser | Test each effect in stage 0. Write our own if necessary |
| Tool control with a mouse feels bad | Test cutting and stitching with simple graphics early in stage 1 |
| Clothes do not fit all bodies | Limit slider range. Add one clothes type at a time |
| Leather facts are wrong | Each fact needs a source |
| Parallel agents use the Claude limits quickly | Work in small tasks. Stop after each stage |

## 20. Left to the builder

Exact shader methods, mesh detail, file formats, test tools, numbers marked as proposals, and the order of tasks inside a stage.

## 21. Sources

- [Weaver: folding wallet steps](https://www.weaverleathersupply.com/pages/how-to-make-your-own-leather-bifold-wallet)
- [Weaver: tool terms](https://www.weaverleathersupply.com/pages/leather-working-tools-terminology)
- [Weaver: leather terms](https://weaverleathersupply.com/pages/leather-terminology)
- [Tandy: beginner tools and projects](https://tandyleather.com/blogs/tandy-blog/beginners-guide-leathercraft-tools-projects)
- [Tandy: thread and needle size](https://tandyleather.com/blogs/tandy-blog/how-to-choose-the-right-thread-and-needle-size-for-hand-sewing-leather)
- [Sailrite: edge finishes](https://www.sailrite.com/how-to-finish-leather-edges)
- [Maze Leather: leather types](https://mazeleather.com/different-types-of-leather/)
- [Leatherworker.net: wallet stitch spacing](https://leatherworker.net/forum/topic/81153-best-stitches-per-inch-and-thread-size-for-wallet-makeing)
- [BestLeather: carpincho](https://bestleather.org/types-of-leather/carpincho/)
- [Argentine rawhide braiding](https://www.newworlder.com/argentine-sogueria)
- [MakeHuman licence](https://github.com/makehumancommunity/mpfb2/blob/master/LICENSE.md)
- [Bevy 0.20](https://bevy.org/news/bevy-0-20/)
