# evens the shirt's cloth: the picture came with old shadows and blue smudges painted in. The local tone is measured on the cloth
# itself (not on the picture, whose pieces are scattered) and replaced by one soft tone; the weave and the small folds stay.
def tom_camisa(o,forca_manga=.92,forca_corpo=.70):
    m=o.data; m.calc_loop_triangles(); uv=m.uv_layers.active.data; P=np.array([(o.matrix_world@v.co)[:] for v in m.vertices]); nv=len(P); T=list(m.loop_triangles); im={}
    for i,mt in enumerate(m.materials):
        q=[n.image for n in mt.node_tree.nodes if n.type=='TEX_IMAGE' and n.image] if mt and mt.use_nodes else []
        if q: w,h=q[0].size; p=np.empty(w*h*4,np.float32); q[0].pixels.foreach_get(p); im[i]=(q[0],p.reshape(h,w,4))
    pai=list(range(nv))
    def raiz(i):
        while pai[i]!=i: pai[i]=pai[pai[i]]; i=pai[i]
        return i
    for e in m.edges: pai[raiz(e.vertices[0])]=raiz(e.vertices[1])
    g=np.array([raiz(i) for i in range(nv)]); manga=np.zeros(nv,bool)
    for k in set(g.tolist()): c=g==k; manga[c]=abs(P[c,0].mean())>.14
    B=[(1/3,1/3),(.6,.2),(.2,.6),(.2,.2),(.45,.45),(.1,.45),(.45,.1)]; med=np.zeros((len(T),3)); mi=[m.polygons[t.polygon_index].material_index for t in T]; ar=np.array([t.area for t in T]); U=[np.array([uv[l].uv[:] for l in t.loops]) for t in T]
    for k,t in enumerate(T):
        if mi[k] not in im: continue
        p=im[mi[k]][1]; h,w=p.shape[:2]; med[k]=np.mean([p[int(np.clip(q[1]*h,0,h-1)),int(np.clip(q[0]*w,0,w-1)),:3] for q in (U[k][0]*(1-a-b)+U[k][1]*a+U[k][2]*b for a,b in B)],0)
    ok=np.array([i in im for i in mi]); lu=med.mean(1); bom=ok&(lu>.55)&(lu<.86); alvo=np.array([np.average(med[bom,c],weights=ar[bom]) for c in range(3)]); lo=np.zeros((nv,3)); pe=np.zeros(nv)
    for k,t in enumerate(T):
        if ok[k]:
            for i in t.vertices: lo[i]+=med[k]*ar[k]; pe[i]+=ar[k]
    lo/=pe.clip(1e-12)[:,None]; lo[pe==0]=alvo; E=np.array([e.vertices[:] for e in m.edges]); gr=np.zeros(nv); np.add.at(gr,E[:,0],1); np.add.at(gr,E[:,1],1)
    # wide tone: what is left of the big light and shade, colour always the shirt's own
    wd=np.clip(lo.mean(1)/alvo.mean(),.88,1.08)
    for _ in range(25): s=np.zeros(nv); np.add.at(s,E[:,0],wd[E[:,1]]); np.add.at(s,E[:,1],wd[E[:,0]]); wd=wd*.4+.6*s/gr.clip(1)
    f=np.where(manga,forca_manga,forca_corpo); novo={i:p.copy() for i,(_,p) in im.items()}; cheio={i:np.zeros(p.shape[:2],bool) for i,(_,p) in im.items()}
    for passo in (0,1):   # first a small margin round each piece, then the pieces themselves
        for k,t in enumerate(T):
            if not ok[k]: continue
            p=im[mi[k]][1]; h,w=p.shape[:2]; a=U[k]*[w,h]; x0,y0=np.floor(a.min(0)).astype(int)-3; x1,y1=np.ceil(a.max(0)).astype(int)+4; d=(a[1,0]-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(a[1,1]-a[0,1])
            if abs(d)<1e-9 or (x1-x0)*(y1-y0)>600000: continue
            X,Y=np.meshgrid(np.arange(x0,x1)+.5,np.arange(y0,y1)+.5); u=((X-a[0,0])*(a[2,1]-a[0,1])-(a[2,0]-a[0,0])*(Y-a[0,1]))/d; v=((a[1,0]-a[0,0])*(Y-a[0,1])-(X-a[0,0])*(a[1,1]-a[0,1]))/d
            e=3.0/max(min(np.linalg.norm(a[1]-a[0]),np.linalg.norm(a[2]-a[1]),np.linalg.norm(a[0]-a[2])),1) if passo==0 else 1e-4; q=(u>-e)&(v>-e)&(u+v<1+e); yy=np.clip(Y[q].astype(int),0,h-1); xx=np.clip(X[q].astype(int),0,w-1); u=u[q].clip(0,1)[:,None]; v=v[q].clip(0,1)[:,None]; W=(1-u-v).clip(0,1); i,j,l=t.vertices
            L_=.5*(lo[i]*W+lo[j]*u+lo[l]*v)+.5*med[k]; w_=(wd[i]*W+wd[j]*u+wd[l]*v); ff=f[i]; c=p[yy,xx,:3]; r=(c.mean(1)/L_.mean(1).clip(.02))[:,None]; r=1+np.tanh((r-1)/.13)*.13 if manga[i] else 1+np.tanh((r-1)/.22)*.22
            limpo=alvo*w_*r; suj=(np.clip(c.mean(1)/alvo.mean(),0,2)); forca=np.maximum(ff,np.clip((.80-suj)/.15,0,1))[:,None]; novo[mi[k]][yy,xx,:3]=c*(1-forca)+limpo*forca
    for i,(q,_) in im.items(): q.pixels.foreach_set(novo[i].clip(0,1).ravel()); q.update(); q.pack()
    print('X tom',alvo.round(3),'materiais',[im[i][0].name for i in im],'mangas',int(manga.sum()),'de',nv)
