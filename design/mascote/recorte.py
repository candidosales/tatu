# Remove o fundo das imagens em gemini/ e gera final/. Rodar de design/mascote: python3 recorte.py
import sys
from PIL import Image, ImageDraw, ImageFilter
import numpy as np
KEY=(255,0,255)
def cut(src, thresh=60, corners_only=False):
    im=Image.open(src).convert("RGB"); w,h=im.size
    m=im.copy()
    seeds=[(0,0),(w-1,0),(0,h-1),(w-1,h-1)]+([] if corners_only else [(w//2,0),(w//2,h-1),(0,h//2),(w-1,h//2)])
    for x,y in seeds:
        if m.getpixel((x,y))!=KEY: ImageDraw.floodfill(m,(x,y),KEY,thresh=thresh)
    bg=(np.array(m)==KEY).all(axis=2)
    a=Image.fromarray(np.where(bg,0,255).astype("uint8")).filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(1))
    out=im.convert("RGBA"); out.putalpha(a)
    return out.crop(out.getbbox())
def square(im,pad=0.06):
    s=int(max(im.size)*(1+2*pad)); c=Image.new("RGBA",(s,s),(0,0,0,0))
    c.paste(im,((s-im.width)//2,(s-im.height)//2),im); return c
import os
os.makedirs("final",exist_ok=True)
for n in ["tatu","tatu-deploy","tatu-ok","tatu-falhou"]:
    im=square(cut(f"gemini/{n}.jpg"))
    for s in [512,256,128,64]: im.resize((s,s),Image.LANCZOS).save(f"final/{n}-{s}.png")
icon=square(cut("gemini/tatu-icone.jpg",thresh=30,corners_only=True),pad=0)
for s in [512,256,128,64]: icon.resize((s,s),Image.LANCZOS).save(f"final/tatu-icone-{s}.png")
flat=square(cut("gemini/tatu-favicon.png",thresh=30,corners_only=True),pad=0)
flat.resize((32,32),Image.LANCZOS).save("final/tatu-icone-32.png")
flat.resize((64,64),Image.LANCZOS).save("final/favicon.ico",sizes=[(16,16),(32,32),(48,48),(64,64)])
apple=Image.new("RGBA",icon.size,(43,38,32,255)); apple.alpha_composite(icon)
apple.convert("RGB").resize((180,180),Image.LANCZOS).save("final/apple-touch-icon.png")
print(sorted(os.listdir("final")))
