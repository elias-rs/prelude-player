import struct,glob,os,sys
for e in sorted({os.path.basename(p).split('-')[0] for p in glob.glob('png/*.png')}):
    im=[(s,open(f'png/{e}-{s}.png','rb').read()) for s in (16,32,48,256)]
    off=6+16*len(im); h=struct.pack('<HHH',0,1,len(im)); b=b''
    for s,d in im: h+=struct.pack('<BBBBHHII',s%256,s%256,0,0,1,32,len(d),off+len(b)); b+=d
    open(os.path.join(sys.argv[1],e+'.ico'),'wb').write(h+b)
