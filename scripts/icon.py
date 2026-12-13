"""Regenerate the app resource with Pillow. The .ico is checked in."""
from pathlib import Path
from PIL import Image, ImageDraw

im = Image.new('RGBA', (512, 512))
d = ImageDraw.Draw(im)
d.rounded_rectangle((12,12,500,500), radius=114, fill='#172449', outline='#355784',width=7)
d.polygon([(71,127),(187,127),(244,222),(309,127),(425,127),(259,402),(144,402),(190,322)], '#819aff')
d.polygon([(71,127),(187,127),(244,222),(190,322)], '#83efff')
d.polygon([(309,127),(425,127),(259,402),(144,402)], '#65cfff')
d.polygon([(379,269),(396,325),(450,344),(396,361),(379,418),(360,361),(306,344),(360,325)],'#f5faff')
im.save(Path(__file__).resolve().parents[1]/'ui'/'yuuri.ico',sizes=[(n,n) for n in (16,24,32,48,64,128,256)])
