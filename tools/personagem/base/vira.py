# the hoodie's parts that faced inward turned to face out (the game draws only a face's front) -- <blend ...>
import bpy,sys,numpy as np
for f in sys.argv[sys.argv.index('--')+1:]:
    bpy.ops.wm.open_mainfile(filepath=f); o=bpy.data.objects['base']; m=o.data; m.use_auto_smooth=True; m.calc_normals_split(); L={}
    for p in m.polygons:
        for l in p.loop_indices: L[p.index,m.loops[l].vertex_index]=np.array(m.loops[l].normal)
    nomes=[x.name for x in m.materials]; virados=set(); uv={(p.index,m.loops[l].vertex_index):m.uv_layers.active.data[l].uv[:] for p in m.polygons for l in p.loop_indices}
    R=o.matrix_world.to_3x3()
    for M in('moletom_detalhes','moletom_capuz'):
        F=[p for p in m.polygons if p.material_index==nomes.index(M)]; pai={}
        def ac(a):
            while pai.setdefault(a,a)!=a: a=pai[a]
            return a
        key=lambda i:tuple(round(x,4) for x in m.vertices[i].co); G={}
        for p in F:
            k=[key(i) for i in p.vertices]
            for q in k[1:]: pai[ac(q)]=ac(k[0])
        for p in F: G.setdefault(ac(key(p.vertices[0])),[]).append(p)
        for g in G.values():
            X=np.array([[*(o.matrix_world@m.vertices[i].co)] for p in g for i in p.vertices]); c=X.mean(0); vol=0; nx=0
            for p in g:
                q=[np.array(o.matrix_world@m.vertices[i].co)-c for i in p.vertices]
                for k in range(1,len(q)-1): vol+=q[0].dot(np.cross(q[k],q[k+1]))/6; nx+=np.cross(q[k]-q[0],q[k+1]-q[0])[0]
            ruim=nx<0 if len(g)==140 else vol<-1e-4
            print('Q',M,len(g),'vol %.1e nx %.1e'%(vol,nx),'VIRA' if ruim else 'fica')
            if ruim: virados|={p.index for p in g}
    for i in virados: m.polygons[i].flip()
    m.update(); N=np.zeros((len(m.loops),3)); pior=0
    for p in m.polygons:
        for l in p.loop_indices:
            v=m.loops[l].vertex_index; n=L[p.index,v]; N[l]=-n if p.index in virados else n
            if max(abs(a-b) for a,b in zip(uv[p.index,v],m.uv_layers.active.data[l].uv))>1e-6: pior+=1
    m.normals_split_custom_set(N.tolist()); m.calc_normals_split(); d=np.array([l.normal[:] for l in m.loops]); e=np.degrees(np.arccos(np.clip((d*N).sum(1),-1,1)))
    print('Q',f.split('/')[-1],'virados',len(virados),'uv fora',pior,'luz fora >3 graus',int((e>3).sum()),'de',len(e)); 
    if not pior and virados: bpy.ops.wm.save_mainfile(filepath=f)
