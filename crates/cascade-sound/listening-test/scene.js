// The picture: a waterfall at dusk that follows the three sliders.
const Picture = (() => {
  const FS = `precision highp float;uniform vec2 r;uniform float t,h,d,w,p;
float H(vec2 v){v=fract(v*vec2(123.34,456.21));v+=dot(v,v+45.32);return fract(v.x*v.y);}
float N(vec2 v){vec2 i=floor(v),f=fract(v);f=f*f*(3.-2.*f);return mix(mix(H(i),H(i+vec2(1,0)),f.x),mix(H(i+vec2(0,1)),H(i+vec2(1,1)),f.x),f.y);}
float F(vec2 v){float a=.5,s=0.;for(int i=0;i<5;i++){s+=a*N(v);v=v*2.03+7.1;a*=.5;}return s;}
void main(){
 vec2 u=gl_FragCoord.xy/r;float asp=r.x/r.y;
 float z=mix(1.25,.62,d);vec2 q=vec2((u.x-.5)*asp,u.y-.2);q/=z;
 vec3 sky=mix(vec3(.98,.62,.42),vec3(.12,.27,.42),smoothstep(0.,.75,u.y));
 sky=mix(sky,vec3(.05,.12,.22),smoothstep(.55,1.15,u.y));
 sky+=.10*smoothstep(.45,.8,F(vec2(u.x*asp*1.6+t*.004,u.y*5.)))*vec3(1.,.7,.6);
 vec3 c=sky;
 float far=.33+.16*F(vec2(u.x*asp*1.7+3.,1.))-.02;
 c=mix(c,mix(vec3(.30,.36,.44),sky,.35),smoothstep(.004,-.004,u.y-far));
 float top=mix(.34,.86,h);
 float lip=top+.05*F(vec2(q.x*3.+9.,2.))-.02;
 float ridge=lip+.10*smoothstep(.12,.7,abs(q.x))*F(vec2(q.x*4.,5.))+.05*smoothstep(.16,.24,abs(q.x));
 float inC=smoothstep(.004,-.004,q.y-ridge)*smoothstep(-.012,.004,q.y);
 float rk=F(vec2(q.x*7.+F(q*4.)*1.2,q.y*3.4));
 vec3 rock=mix(vec3(.035,.075,.10),vec3(.13,.21,.25),rk*rk*1.6);
 rock+=vec3(.55,.30,.17)*smoothstep(.55,.8,rk)*.22*smoothstep(0.,top,q.y);
 rock*=.75+.35*smoothstep(-.8,.8,-q.x);
 c=mix(c,rock,inC);
 float fall=clamp((lip-q.y)/top,0.,1.);
 float wd=.115+.05*fall+.025*(F(vec2(q.y*5.,3.))-.5);
 float e=smoothstep(wd,wd-.05,abs(q.x+.015*sin(q.y*6.)));
 float sp=t*mix(.9,1.5,h)*p;
 float s1=F(vec2(q.x*46.,(sqrt(fall+.02)*2.6-sp)*2.2));
 float s2=N(vec2(q.x*120.,(sqrt(fall+.02)*4.-sp*1.35)*3.));
 float wt=e*smoothstep(.0,.03,lip-q.y)*step(-.01,q.y);
 float body=smoothstep(.22,.75,s1*.75+s2*.35);
 vec3 water=mix(vec3(.33,.52,.60),vec3(.97,.98,.96),body);
 water=mix(water,vec3(1.,.80,.66),.25*smoothstep(0.,.14,q.x+.04)*(1.-fall));
 c=mix(c,water,wt*(.55+.45*body));
 float pool=smoothstep(.004,-.004,q.y);
 float dy=max(-q.y,.0001);
 float rip=N(vec2(q.x*14./(dy*5.+.35),dy*60.+t*1.4*p))*.6+N(vec2(q.x*30./(dy*5.+.35),dy*130.+t*2.*p))*.4;
 vec3 pw=mix(vec3(.10,.25,.32),vec3(.03,.09,.14),smoothstep(0.,.32,dy));
 pw+=vec3(.75,.85,.86)*smoothstep(.62,.9,rip)*(.55*exp(-abs(q.x)*3.)+.12);
 pw+=vec3(.9,.5,.32)*.14*smoothstep(.55,.9,rip);
 c=mix(c,pw,pool);
 float m=F(vec2(q.x*3.+t*.05*p,q.y*4.-t*.12*p));
 float mist=exp(-pow(abs(q.x)/(.30+.16*h),2.))*exp(-abs(q.y-.01)/(.07+.10*h))*(.55+.9*m);
 c=mix(c,vec3(.93,.95,.95),clamp(mist,0.,.93));
 c=mix(c,mix(sky,vec3(.55,.60,.64),.5),d*d*.34*step(u.y,ridge*z+.2));
 if(w>.01){vec2 v=vec2(u.x*asp+u.y*.10,u.y);float a=0.;
  for(int i=0;i<3;i++){float k=float(i);vec2 g=vec2(v.x*(70.+45.*k),v.y*(3.2+k)+t*(4.6+k*1.3)*p);float id=H(vec2(floor(g.x),floor(g.y)+k*7.));
   float x=abs(fract(g.x)-.5);a+=step(1.-.42*w,id)*smoothstep(.16,.02,x)*smoothstep(0.,.25,fract(g.y))*smoothstep(1.,.45,fract(g.y))*(.42-.1*k);}
  c=mix(c,c*.8+vec3(.03,.05,.07),w*.7);c+=a*vec3(.62,.72,.78)*.75;}
 c*=1.-.28*pow(length((u-vec2(.5,.55))*vec2(.9,1.)),2.);
 c+=(H(gl_FragCoord.xy+t)-.5)*.018;
 gl_FragColor=vec4(c,1.);}`;
  function start(cv, get) {
    const g = cv.getContext("webgl", { antialias: false, alpha: false });
    if (!g) return;
    const sh = (k, s) => { const o = g.createShader(k); g.shaderSource(o, s); g.compileShader(o); return o; };
    const pr = g.createProgram();
    g.attachShader(pr, sh(g.VERTEX_SHADER, "attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}"));
    g.attachShader(pr, sh(g.FRAGMENT_SHADER, FS));
    g.linkProgram(pr);
    if (!g.getProgramParameter(pr, g.LINK_STATUS)) return;
    g.useProgram(pr);
    g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer());
    g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
    g.enableVertexAttribArray(0);
    g.bindAttribLocation(pr, 0, "a");
    g.vertexAttribPointer(g.getAttribLocation(pr, "a"), 2, g.FLOAT, false, 0, 0);
    const U = Object.fromEntries(["r", "t", "h", "d", "w", "p"].map((k) => [k, g.getUniformLocation(pr, k)]));
    const still = matchMedia("(prefers-reduced-motion: reduce)");
    let now = [0.5, 0.5, 0], clock = 40, last = 0, flow = 0.35, shown = true, scale = 0.7, slow = 0, dirty = true;
    new IntersectionObserver(([e]) => (shown = e.isIntersecting)).observe(cv);
    const size = new ResizeObserver(() => (dirty = true));
    size.observe(cv);
    function draw(ms) {
      requestAnimationFrame(draw);
      if (!shown) return;
      const { scene, on } = get();
      const dt = Math.min(0.05, (ms - last) / 1000);
      if (ms - last > 45) { if (++slow > 25 && scale > 0.35) { scale *= 0.75; slow = 0; dirty = true; } } else slow = Math.max(0, slow - 1);
      last = ms;
      const moved = scene.some((v, i) => Math.abs(v - now[i]) > 0.002);
      now = now.map((v, i) => v + (scene[i] - v) * (still.matches ? 1 : Math.min(1, dt * 5)));
      flow += ((on ? 1 : 0.35) - flow) * dt * 3;
      if (still.matches && !moved && !dirty) return;
      if (!still.matches) clock += dt * flow;
      if (dirty) {
        const k = Math.min(devicePixelRatio, 2) * scale;
        cv.width = Math.max(2, cv.clientWidth * k); cv.height = Math.max(2, cv.clientHeight * k);
        g.viewport(0, 0, cv.width, cv.height); dirty = false;
      }
      g.uniform2f(U.r, cv.width, cv.height); g.uniform1f(U.t, clock);
      g.uniform1f(U.h, now[0]); g.uniform1f(U.d, now[1]); g.uniform1f(U.w, now[2]); g.uniform1f(U.p, 1);
      g.drawArrays(g.TRIANGLES, 0, 3);
    }
    requestAnimationFrame(draw);
  }
  return { start };
})();
