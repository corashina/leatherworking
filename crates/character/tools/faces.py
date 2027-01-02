"""Makes the pictures of the customers in crates/app/pictures: the faces in customers.webp, and the
customers behind the counter in busts.webp.

    python3 crates/character/tools/faces.py list <folder>     writes <folder>/list.json
    cargo run -p character --example view -- <folder>/list.json
    python3 crates/character/tools/faces.py join <folder>     writes customers.webp and busts.webp

Needs Pillow. The order is the order of crates/shop/data/customers.json. The first row is calm, and
the second row is happy. A third argument selects one customer for `list`.
"""
import json
import os
import sys


# id, body type (0 to 1), hair, colours of skin, hair and eyes, clothes and their colour, beard,
# values of the sliders, and other colours. The names are the names of `character::Look`.
def p(id,bt,hair,skin,hairc,eyes,top,tc,fh="None",v={},c={}):
    return dict(id=id,bt=bt,hair=hair,skin=skin,hairc=hairc,eyes=eyes,top=top,tc=tc,fh=fh,v=v,c=c)
BR=[104,74,46]; GR=[92,112,84]; BL=[96,128,150]; DK=[58,38,26]
P=[
 p("rosa",0,"CurledBob",[222,172,142],[120,58,34],BR,"Scoop",[214,196,160],v=dict(weight=.6,face_fullness=.7,cheeks=.6,head_round=.5),c=dict(blush=.6,lipstick=.3)),
 p("emil",1,"SidePart",[226,182,156],[150,128,96],BL,"Sweater",[66,92,128],"Moustache",v=dict(weight=.4,head_square=.5,nose_width=.4)),
 p("noor",.05,"Ponytail",[186,130,96],[34,24,22],DK,"Scoop",[110,168,172],v=dict(head_oval=.6,eye_size=.3),c=dict(eye_liner=.4)),
 p("walter",1,"CombedBack",[228,184,164],[196,194,190],BL,"Sweater",[112,86,62],"ShortBeard",v=dict(head_long=.5,cheeks=-.5,face_fullness=-.3,nose_length=.5)),
 p("ines",.05,"FringeBob",[216,166,136],[30,26,30],GR,"Tee",[40,40,46],v=dict(head_heart=.5),c=dict(lipstick=.8,eye_liner=.5)),
 p("tariq",1,"Short",[150,100,70],[26,20,18],DK,"Tee",[196,98,52],"Stubble",v=dict(head_square=.4,jaw=.4,muscle=.3)),
 p("greta",.1,"Braid",[232,186,164],[206,168,104],GR,"LongSleeve",[104,132,76],v=dict(head_round=.4,nose_tip=.3),c=dict(freckles=.8,blush=.5)),
 p("hugo",1,"Quiff",[224,176,150],[96,60,38],BR,"Sweater",[126,54,58],"Goatee",v=dict(head_long=.6,ear_size=.4,cheekbones=.3)),
 p("mei",.05,"SideBob",[228,188,152],[22,20,24],DK,"Scoop",[58,64,82],v=dict(head_oval=.5,eye_inner_fold=.7,nose_bridge=-.3)),
 p("oscar",1,"Short",[196,140,110],[150,148,144],BL,"Sweater",[46,62,86],"FullBeard",v=dict(weight=.5,nose_width=.5,brow_depth=.4)),
 p("lena",.05,"Waves",[236,196,174],[152,66,34],GR,"Sweater",[156,120,70],v=dict(head_heart=.3,eye_size=.2),c=dict(freckles=.6)),
 p("samuel",1,"Shaved",[96,62,44],[20,16,14],DK,"Tee",[236,232,224],"ShortBeard",v=dict(weight=.4,face_fullness=.5,lower_lip=.5,nose_width=.6)),
 p("yara",0,"Afro",[122,80,56],[28,20,18],DK,"Scoop",[204,150,60],v=dict(head_oval=.4,lower_lip=.4,upper_lip=.4,nose_width=.3)),
 p("ivan",1,"Bald",[222,172,146],[120,90,60],BL,"LongSleeve",[150,58,46],"FullBeard",v=dict(muscle=.5,head_square=.6,jaw=.5,neck=.4)),
 p("clara",0,"Long",[240,202,184],[62,40,30],BR,"Scoop",[120,44,64],v=dict(head_oval=.7,nose_width=-.3),c=dict(lipstick=.5,eye_shadow=.3)),
 p("david",1,"Short",[176,122,88],[44,30,24],BR,"Tee",[196,168,58],v=dict(head_round=.4,ear_wing=.5,cheeks=.3)),
]

SIZE = 160
BUST = (320, 400)
# The busts are in this many columns. The happy ones are in the row below the calm ones.
COLUMNS = 8
MOODS = ("calm", "happy")


def top(person):
    """The height of the top of the head, in cm."""
    return 164 if person["bt"] < 0.5 else 177


def pictures(folder, only):
    for q in P:
        if only and q["id"] not in only:
            continue
        for mood in MOODS:
            happy = mood == "happy"
            values = dict(q["v"], body_type=q["bt"], mouth_corners=0.1, eye_open=0.35)
            colors = dict(skin=q["skin"], eyes=q["eyes"], hair=q["hairc"], **q["c"])
            if happy:
                values.update(
                    mouth_corners=1.0, smile=1.0, mouth_width=0.8, brow_height=0.8, eye_open=0.5,
                    cheeks=min(1, values.get("cheeks", 0) + 0.5),
                )
                colors["blush"] = min(1, colors.get("blush", 0.2) + 0.25)
            wear = {"Parts": {"top": q["top"], "bottom": "Trousers"}}
            look = dict(values=values, colors=colors, hair=q["hair"], facial_hair=q["fh"],
                        outfit=dict(wear=wear, top_color=q["tc"]))
            yield {
                "file": os.path.join(folder, f"{q['id']}_{mood}_bust.png"),
                "look": look,
                "from": [0, top(q) - 24, 148],
                "to": [0, top(q) - 27, 0],
                "size": [BUST[0] * 2, BUST[1] * 2],
                "turn": 3 if happy else -10,
            }
            yield {
                "file": os.path.join(folder, f"{q['id']}_{mood}.png"),
                "look": look,
                "from": [0, top(q) - 11, 80],
                "to": [0, top(q) - 13, 0],
                "size": [SIZE * 2, SIZE * 2],
                "turn": 4 if happy else -16,
            }


def cut_out(path):
    """The picture, and a mask without the background of the example, which has one colour."""
    from PIL import Image, ImageChops, ImageDraw, ImageFilter

    picture = Image.open(path).convert("RGB")
    plain = Image.new("RGB", picture.size, picture.getpixel((2, 2)))
    change = ImageChops.difference(picture, plain).convert("L")
    mask = change.point(lambda v: 255 if v > 2 else 0)
    # A light on the hair can have the same colour, so only the outer area counts.
    for corner in [(0, 0), (picture.width - 1, 0)]:
        ImageDraw.floodfill(mask, corner, 128)
    return picture, mask.point(lambda v: 0 if v == 128 else 255).filter(ImageFilter.BoxBlur(1))


def join(folder):
    from PIL import Image, ImageFilter

    here = os.path.dirname(os.path.abspath(__file__))
    target = os.path.join(here, "../../app/pictures")
    faces = Image.new("RGB", (SIZE * len(P), SIZE * 2))
    rows = (len(P) + COLUMNS - 1) // COLUMNS
    busts = Image.new("RGBA", (BUST[0] * COLUMNS, BUST[1] * rows * 2))
    for i, q in enumerate(P):
        for row, (mood, back) in enumerate(zip(MOODS, [(122, 98, 74), (226, 172, 84)])):
            face, mask = cut_out(os.path.join(folder, f"{q['id']}_{mood}.png"))
            face = Image.composite(face, Image.new("RGB", face.size, back), mask)
            faces.paste(face.resize((SIZE, SIZE), Image.LANCZOS), (i * SIZE, row * SIZE))
            bust, mask = cut_out(os.path.join(folder, f"{q['id']}_{mood}_bust.png"))
            # One pixel less, so the edge has no light from the background.
            bust.putalpha(mask.filter(ImageFilter.MinFilter(3)))
            place = (i % COLUMNS * BUST[0], (i // COLUMNS * 2 + row) * BUST[1])
            busts.paste(bust.resize(BUST, Image.LANCZOS), place)
    faces.save(os.path.join(target, "customers.webp"), quality=86, method=6)
    busts.save(os.path.join(target, "busts.webp"), quality=86, alpha_quality=90, method=6)


if __name__ == "__main__":
    what, folder, *only = sys.argv[1:]
    folder = os.path.abspath(folder)
    if what == "list":
        with open(os.path.join(folder, "list.json"), "w") as file:
            json.dump(list(pictures(folder, only)), file)
    else:
        join(folder)
