# the loose nozzle for the mod: positions, normals, texture places, triangles; tilted as it goes in a tank, its origin 5 cm before the spout's end
import bpy,sys,math,struct,numpy as np
o=bpy.data.objects['bico']; m=o.data; m.calc_loop_triangles(); m.use_auto_smooth=True; m.calc_normals_split()
X=np.array([v.co for v in m.vertices]); t=X[X[:,0]>.186].mean(0); b=X[(X[:,0]>.135)&(X[:,0]<.150)&(X[:,2]>.24)].mean(0); s=(t-b)/np.linalg.norm(t-b); print('Q ponta',t.round(3),'direcao',s.round(3))
e=math.atan2(s[2],s[0]); g=-math.radians(35)-e; c,k=math.cos(g),math.sin(g); R=np.array([[c,0,-k],[0,1,0],[k,0,c]]); A=np.array([[0,-1,0],[0,0,1],[-1,0,0]])@R; org=t-s*.05
f=lambda v:A@v; seen={}; V=[]; I=[]; uv=m.uv_layers.active.data
for tr in m.loop_triangles:
    q=[]
    for l in tr.loops:
        p=f(np.array(m.vertices[m.loops[l].vertex_index].co)-org); n=f(np.array(m.loops[l].normal)); u=uv[l].uv; key=struct.pack('<8f',*(round(float(x),5) for x in (*p,*n,u[0],1-u[1])))
        if key not in seen: seen[key]=len(V); V.append(key)
        q.append(seen[key])
    I+=[q[0],q[2],q[1]]
assert len(V)<65535; open(sys.argv[-1],'wb').write(struct.pack('<II',len(V),len(I))+b''.join(V)+struct.pack('<%dH'%len(I),*I))
h=np.array([.0015,0,(225-324)*.0015]); print('Q vertices',len(V),'indices',len(I),'mangueira',f(h-org).round(4).tolist(),'sai',f(np.array([0,0,-1.])).round(4).tolist(),'ponta',f(t-org).round(3))
