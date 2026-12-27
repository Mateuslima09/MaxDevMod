# the converted pictures and mesh, put back on the character: is what the game gets right?
import bpy,sys,os,math
import numpy as np
def abre(p,nome):   # DXT1/DXT5, or the DX10 header's BC1/BC3, decoded by hand
    d=open(p,'rb').read(); h,w=(int.from_bytes(d[i:i+4],'little') for i in (12,16)); cc=d[84:88]; o=128; t={b'DXT1':1,b'DXT5':3}.get(cc)
    if cc==b'DX10': o=148; t={70:1,71:1,72:1,76:3,77:3,78:3}[int.from_bytes(d[128:132],'little')]
    n=(w//4)*(h//4); z=8 if t==1 else 16; a=np.frombuffer(d,np.uint8,n*z,o).reshape(n,z); q=a[:,-8:]; c=q[:,:4].copy().view('<u2').astype(int)
    rgb=np.stack([(c>>11)*255/31,((c>>5)&63)*255/63,(c&31)*255/31],-1); A,Z=rgb[:,0],rgb[:,1]; op=((c[:,0]>c[:,1])|(t==3))[:,None]
    pal=np.stack([A,Z,np.where(op,(2*A+Z)/3,(A+Z)/2),np.where(op,(A+2*Z)/3,0)],1); b=q[:,4:].copy().view('<u4')[:,0]; ix=(b[:,None]>>(2*np.arange(16,dtype=np.uint32)))&3; px=np.take_along_axis(pal,ix[:,:,None].astype(int).repeat(3,2),1); al=np.full((n,16),255.0)
    if t==3:
        a0,a1=a[:,0].astype(float),a[:,1].astype(float); g=a0>a1; P=[a0,a1]+[np.where(g,((7-k)*a0+k*a1)/7,((5-k)*a0+k*a1)/5 if k<5 else (0 if k==5 else 255)) for k in range(1,7)]; P=np.stack(P,1); bits=np.zeros(n,np.uint64)
        for k in range(6): bits|=a[:,2+k].astype(np.uint64)<<np.uint64(8*k)
        al=np.take_along_axis(P,((bits[:,None]>>(3*np.arange(16,dtype=np.uint64)))&np.uint64(7)).astype(int),1)
    r=np.concatenate([px,al[:,:,None]],2).reshape(h//4,w//4,4,4,4).transpose(0,2,1,3,4).reshape(h,w,4)[::-1]/255
    im=bpy.data.images.new(nome,w,h,alpha=True); im.pixels.foreach_set(r.astype(np.float32).ravel()); im.update(); im.pack(); print('V',nome,cc,'BC%d'%t,(w,h),'alfa',round(al.min()),round(al.mean()),round(al.max())); return im
S,C=sys.argv[-2:]; o=bpy.data.objects['base']; arm=bpy.data.objects['esqueleto']; sc=bpy.context.scene
for m in o.data.materials:
    k=m.node_tree; im=abre('%s/wb_%s.dds'%(C,m['westplay_tex']),m.name)
    for n in k.nodes:
        if n.type=='TEX_IMAGE': n.image=im
arm.animation_data.action=bpy.data.actions['andar']; sc.frame_set(9); sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'
w=bpy.data.worlds.new('w'); sc.world=w; w.color=(.34,.34,.37)
for r,e in (((50,0,-50),2.8),((60,0,150),1.6)):
    l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=[math.radians(a) for a in r]; sc.collection.objects.link(l)
c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=560; sc.render.resolution_y=900
for i,(z,e,g) in enumerate(((.9,1.9,25),(1.62,.42,25),(1.35,1.0,200),(.9,1.9,200))):
    g=math.radians(g); c.location=(math.sin(g)*4,-math.cos(g)*4,z); c.rotation_euler=(math.pi/2,0,g); c.data.ortho_scale=e; sc.render.filepath='%s/dd_%02d.jpg'%(S,i); bpy.ops.render.render(write_still=True)
