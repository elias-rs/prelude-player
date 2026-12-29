import re,sys,json
clave=open(sys.argv[1],encoding='utf-8').read()
path=re.search(r'<path[^>]*d="([^"]+)"',clave).group(1)
ext="mp3 aac m4a m4b ogg oga opus wma mp2 mpc spx amr ra ac3 dts flac alac ape wv tta dsf dff wav aiff aif au caf voc mka mid midi mod xm it s3m".split()
fam={}
for e in ext:
    fam[e]=('#0FB5A6','#0B5E7D') if e in "mp3 aac m4a m4b ogg oga opus wma mp2 mpc spx amr ra ac3 dts".split() else ('#A13CF2','#3B1477') if e in "flac alac ape wv tta dsf dff".split() else ('#4C8DFF','#1B2A6B') if e in "wav aiff aif au caf voc mka".split() else ('#FF8A3C','#9B2C5E')
def clef(cx,cy,h,fill): # a clave tem 24 de lado
    k=h/24
    return f'<g transform="translate({cx-h/2} {cy-h/2}) scale({k})"><path fill="{fill}" fill-rule="evenodd" transform="translate(12 12) scale(0.03186) translate(-513.3 -506.2)" d="{path}"/></g>'
def icon(e,s):
    a,b=fam[e]; u=e.upper()
    if s>=48:
        f={2:60,3:58,4:49}[len(u)]
        body=f'''<path d="M58 8h104l54 54v164a22 22 0 0 1-22 22H58a22 22 0 0 1-22-22V30A22 22 0 0 1 58 8z" fill="#fff" stroke="#00000030" stroke-width="{3 if s>48 else 5}"/>
<path d="M162 8l54 54h-36a18 18 0 0 1-18-18z" fill="{a}" opacity=".45"/>{clef(118,88,150,f'url(#g{e}{s})')}
<rect x="18" y="162" width="220" height="70" rx="20" fill="url(#g{e}{s})"/><text x="128" y="{197+f*0.36}" font-size="{f}" text-anchor="middle" fill="#fff">{u}</text>'''
    elif s==32:
        f={2:92,3:86,4:70}[len(u)]
        body=f'''<path d="M52 4h112l60 60v166a22 22 0 0 1-22 22H52a22 22 0 0 1-22-22V26A22 22 0 0 1 52 4z" fill="#fff" stroke="#00000040" stroke-width="8"/>
{clef(112,74,150,f'url(#g{e}{s})')}<rect x="4" y="140" width="248" height="100" rx="24" fill="url(#g{e}{s})"/><text x="128" y="{190+f*0.36}" font-size="{f}" text-anchor="middle" fill="#fff">{u}</text>'''
    else:
        body=f'''<path d="M44 0h116l68 68v164a24 24 0 0 1-24 24H44a24 24 0 0 1-24-24V24A24 24 0 0 1 44 0z" fill="url(#g{e}{s})"/><path d="M160 0l68 68h-68z" fill="#ffffff80"/>{clef(122,142,235,'#fff')}'''
    return f'<svg viewBox="0 0 256 256" width="{s}" height="{s}"><defs><linearGradient id="g{e}{s}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs>{body}</svg>'
sizes=[256,48,32,16]; pos={}; out=[]
for i,e in enumerate(ext):
    x0,y0=(i%5)*360,(i//5)*256
    for s,(dx,dy) in zip(sizes,[(0,0),(264,0),(264,56),(264,96)]):
        out.append(f'<div style="left:{x0+dx}px;top:{y0+dy}px">{icon(e,s)}</div>'); pos[f'{e}-{s}']=[x0+dx,y0+dy,s]
open('folha.html','w',encoding='utf-8').write('<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:transparent}div{position:absolute;line-height:0}text{font-family:"Segoe UI";font-weight:800}</style>'+''.join(out))
json.dump(pos,open('pos.json','w'))
