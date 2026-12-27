/* Basm 0.0.1 · the drawings: the dragon, and other things in the same carved style.

   In a page:   <basm-figure heads="1" specs></basm-figure>     <basm-art name="castle"></basm-art>
   Anywhere:    Basm.dragon({ heads: 3, specs: true })  and  Basm.art('castle')  return an SVG string
                (also from require('./basm.js') in Node, for videos, images and build scripts).

   The dragon
     heads   how many heads, from 1 to 12.
     specs   the first head wears glasses and a beard.
     sprout  one more head is just coming up out of the ground. heads="0" sprout draws only that one.
     simple  no scales or cut marks: use it below about 120 pixels.
     fit     "cover" fills the box it is given and crops the bottom of the necks (for tiles).
   New heads always rise from the ground beside the others, never from a neck.

   Both take label (what a screen reader says; art without one is treated as decoration) and, outside a page,
   colors: { body, crest, spot, lens, pale, glow, ink, cut }. In a page the colours come from the --basm-* variables,
   which basm.css sets for every tile and band. cut must be the colour behind the drawing. */
(function (root) {
  const COLORS = { body: '#FCB315', crest: '#C0A9B3', spot: '#A62C37', lens: '#004F46', pale: '#FFFFFF', glow: '#FCB315', ink: '#111314', cut: '#16302D' };
  const round = v => +v.toFixed(1);

  // The curve of the neck, as points at even distances. off() is a point beside it, put() places a shape on it.
  const CURVES = [[[300, 450], [300, 330], [96, 352], [96, 214]], [[96, 214], [96, 138], [146, 102], [212, 102]]];
  const NECK = 'M300 450C300 330 96 352 96 214C96 138 146 102 212 102H232';
  const points = [], dist = [0];
  CURVES.forEach(p => { for (let i = 0; i <= 200; i++) { const t = i / 200, u = 1 - t;
    points.push([0, 1].map(a => u * u * u * p[0][a] + 3 * u * u * t * p[1][a] + 3 * u * t * t * p[2][a] + t * t * t * p[3][a])); } });
  for (let i = 1; i < points.length; i++) dist.push(dist[i - 1] + Math.hypot(points[i][0] - points[i - 1][0], points[i][1] - points[i - 1][1]));
  const LENGTH = dist[dist.length - 1];
  const at = s => { let i = Math.max(1, dist.findIndex(v => v >= s)); while (i > 1 && dist[i] === dist[i - 1]) i--;
    const p = points[i - 1], q = points[i]; return { x: q[0], y: q[1], a: Math.atan2(q[1] - p[1], q[0] - p[0]) }; };
  const off = (s, o) => { const p = at(s); return round(p.x - Math.sin(p.a) * o) + ' ' + round(p.y + Math.cos(p.a) * o); };
  const put = (s, y, d, fill) => { const p = at(s);
    return `<path transform="translate(${round(p.x)} ${round(p.y)}) rotate(${round(p.a * 180 / Math.PI)}) translate(0 ${y})" d="${d}" fill="${fill}"/>`; };

  // Everything is drawn with these. F: a flat shape. P: a part, with a carved gap around it. S: a line. C: a circle.
  // G: a list of cut marks, each [x, y, angle, length, thickness, colour], thick in the middle and pointed at both ends.
  function pen(colors) {
    const v = {};
    for (const name in COLORS) v[name] = colors ? colors[name] || COLORS[name] : `var(--basm-${name}, ${COLORS[name]})`;
    const { body: b, crest: c, spot: red, lens: l, pale, glow, ink: k, cut } = v, w = '#FFFFFF', n = round;
    const F = (d, f, x = '') => `<path d="${d}" fill="${f}" ${x}/>`;
    const S = (d, s, t) => `<path d="${d}" fill="none" stroke="${s}" stroke-width="${t}" stroke-linecap="round" stroke-linejoin="round"/>`;
    const P = (d, f, t = 6) => F(d, f, `stroke="${cut}" stroke-width="${t}" stroke-linejoin="round" paint-order="stroke"`);
    const C = (x, y, r, f, t = 0) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${f}"${t ? ` stroke="${cut}" stroke-width="${t}"` : ''}/>`;
    const G = marks => marks.map(([x, y, a, len = 22, t = 5, f = cut]) =>
      `<path transform="translate(${n(x)} ${n(y)}) rotate(${n(a)})" d="M${-len / 2} 0Q0 ${-t} ${len / 2} 0Q0 ${t * .5} ${-len / 2} 0Z" fill="${f}"/>`).join('');

    function dragon(specs, simple) {
      let s = '';
      const spikes = simple ? 5 : 8;
      for (let i = 0; i < spikes; i++) {
        const q = LENGTH * (.2 + .76 * i / (spikes - 1)), h = simple ? 44 + i * 8 : 34 + i * 5, W = simple ? 24 : 17;
        s += put(q, -32, `M${-W} 6C${-W + 2} ${n(-h * .5)} ${-W - 6} ${n(-h * .8)} ${-W - 18} ${-h}C${n(W * .3)} ${n(-h * .9)} ${W} ${n(-h * .4)} ${W} 6Z`, i % 2 && !simple ? red : c);
        if (!simple) s += put(q, -32, `M-3 0C-3 ${n(-h * .4)} -8 ${n(-h * .62)} -14 ${n(-h * .76)}C-1 ${n(-h * .6)} 3 ${n(-h * .3)} 3 0Z`, cut);
      }
      s += S(NECK, cut, 88) + S(NECK, b, 76);
      if (!simple) {   // belly and scales
        const edge = [], back = [];
        for (let q = 0; q <= LENGTH; q += 8) { edge.push(off(q, 17)); back.unshift(off(q, 38)); }
        s += F('M' + edge.concat(back).join('L') + 'Z', c) + S('M' + edge.join('L'), cut, 4.5);
        for (let q = 8; q < LENGTH - 6; q += 17) s += S(`M${off(q, 17)}L${off(q + 4, 39)}`, cut, 4);
        for (let q = 6, r = 0; q < LENGTH - 14; q += 13, r++) (r % 2 ? [-29, -11, 5] : [-20, -2]).forEach(y => {
          s += put(q, y, 'M6 -8.5C-8 -8 -8 8 6 8.5C-2.5 5 -2.5 -5 6 -8.5Z', cut); });
      }
      if (specs) {   // beard
        s += P('M334 146C340 212 308 252 264 270C274 238 268 206 256 154Z', c) + P('M274 150C274 214 246 244 208 256C220 224 218 194 208 146Z', simple ? c : red);
        if (!simple) s += G([[306, 206, -58, 60, 7], [292, 222, -54, 40, 5], [322, 186, -66, 34, 5], [244, 200, -66, 58, 7], [232, 214, -60, 38, 5]]);
      }
      s += P('M246 66C238 34 208 14 170 14C192 30 202 48 206 78Z', pale);   // horn, then head and grin
      if (!simple) s += G([[212, 40, 42, 36, 5], [222, 56, 48, 26, 4]]);
      s += P('M178 118C178 74 208 52 250 54C276 56 288 68 304 72C338 70 366 72 368 96C370 116 348 124 324 125C340 128 344 134 338 142C334 160 314 168 290 168H218C192 166 178 146 178 118Z', b) +
        F('M266 124L324 125C342 125 350 121 358 115C352 134 344 140 330 146C304 154 280 146 266 124Z', w, `stroke="${k}" stroke-width="7" stroke-linejoin="round"`) +
        S(simple ? 'M296 127V148M322 127V147' : 'M286 127V145M304 127V149M322 127V147M338 125V139', k, 4) + S('M344 88a5.5 5.5 0 1 1-7 5', k, 5);
      if (specs) s += F('M210 78H282L291 93L278 116H226L210 101Z', l, `stroke="${k}" stroke-width="12" stroke-linejoin="round"`) + S('M210 88L180 86', k, 11) + S('M234 104C242 91 256 91 264 104', k, 6.5);
      else s += F('M226 100C236 80 262 78 276 94C264 112 240 114 226 100Z', w, `stroke="${k}" stroke-width="6" stroke-linejoin="round"`) + C(256, 96, 8, k);
      if (!simple) s += G([[222, 140, 8, 26, 4.5], [218, 152, 8, 34, 4.5], [246, 158, 2, 28, 4], [316, 80, 4, 24, 4]]);
      return s;
    }

    const ray = (i)=>`<g transform="translate(150 150) rotate(${i*30})"><path d="M-17 -62C-26 -88 8 -104 -8 -138C26 -118 28 -88 17 -62Z" fill="${i%2?red:c}"/><path d="M-4 -70C-6 -88 10 -98 6 -116C16 -98 8 -86 4 -70Z" fill="${cut}"/></g>`;
    const limb = (d,f,t=24)=>S(d,cut,t+11)+S(d,f,t);
    const fir = (x,y,s)=>`<g transform="translate(${x} ${y}) scale(${s})">${P('M0 -70L30 -26H16L38 6H-38L-16 -26H-30Z',c,6/s)}${G([[-2,-40,112,20,4],[8,-10,112,26,5],[-14,-8,112,20,4]])}<rect x="-5" y="6" width="10" height="16" fill="${c}"/></g>`;

    // Each drawing is 300 wide and 280 high.
    const things = {
      // The balaur of the tales: three heads, sized like the other drawings. The strip under the ground hides the ends of the necks.
      balaur: () => '<g transform="translate(16.5 27.5) scale(.89)">'+[[62,8,.55],[2,94,.36],[164,94,.36]].map(([x,y,s])=>`<g transform="translate(${x} ${y}) scale(${s})">${dragon(false,true)}</g>`).join('')+`<rect y="250" width="300" height="30" fill="${cut}"/>`+S('M10 250H292',c,7.9)+'</g>',

      sneaker: () => P('M46 112L108 92C120 132 150 154 192 164C238 174 262 186 262 216H44C40 178 42 146 46 112Z',b)+P('M46 112L76 102C80 140 80 180 76 216H44C40 178 42 146 46 112Z',c,5)+P('M212 169C246 178 262 190 262 216H196C196 196 200 180 212 169Z',c,5)+
        P('M36 214H268C272 238 260 252 240 252H58C40 252 32 236 36 214Z',pale)+S('M46 233H258',cut,4)+G([...Array(11)].map((_,i)=>[62+i*18,243,90,13,4]))+S('M112 122L132 108M126 140L146 124M144 153L162 138M164 162L180 148',pale,7)+
        G([[100,186,-14,44,6],[112,200,-10,56,6],[140,184,8,40,5],[60,150,84,40,5],[58,190,88,30,5],[230,196,24,34,5],[94,160,-30,34,5]])+G([[22,120,0,30,6,red],[12,146,0,34,6,red],[20,172,0,28,6,red]]),

      keyboard: () => P('M34 116H266A12 12 0 0 1 278 128V232A12 12 0 0 1 266 244H34A12 12 0 0 1 22 232V128A12 12 0 0 1 34 116Z',b)+F('M36 164H264V232H36Z',w)+S([...Array(7)].map((_,i)=>`M${n(64.500+i*28.500)} 164V232`).join(''),k,4)+[0,1,3,4,5].map(i=>`<rect x="${n(56+i*28.500)}" y="162" width="17" height="40" fill="${k}"/>`).join('')+
        [58,90,122].map(x=>C(x,140,11,c)+S(`M${x} 140L${x+5} 132`,k,4)).join('')+G([[170,134,0,50,6],[200,146,0,96,6],[240,134,0,40,6]])+
        S('M112 88V36L170 22V76',c,9)+`<ellipse cx="99" cy="90" rx="17" ry="13" fill="${c}"/><ellipse cx="157" cy="78" rx="17" ry="13" fill="${c}"/>`+G([[142,42,-14,46,5]])+S('M214 90V48C226 56 232 62 230 74',red,8)+`<ellipse cx="203" cy="91" rx="14" ry="11" fill="${red}"/>`,

      kettlebell: () => S('M108 134C78 34 222 34 192 134',b,30)+P('M150 100C206 100 238 140 238 184C238 220 220 244 200 254H100C80 244 62 220 62 184C62 140 94 100 150 100Z',b)+C(150,184,38,c,6)+F('M150 158L172 184L150 210L128 184Z',red)+F('M150 172L160 184L150 196L140 184Z',w)+
        G([[80,176,-80,60,7],[92,172,-78,44,6],[90,214,-122,34,6],[104,228,-140,30,5],[212,150,56,36,5],[224,176,78,40,6],[216,212,112,34,6],[124,60,-42,34,5],[176,60,42,34,5]])+S('M70 262H230',c,7),

      laptop: () => P('M66 60H234A14 14 0 0 1 248 74V196H52V74A14 14 0 0 1 66 60Z',b)+`<rect x="68" y="76" width="164" height="106" fill="${k}"/>`+S('M84 96L98 108L84 120M108 122H128',glow,8)+S('M84 146H140M152 146H180M84 164H118M130 164H204',c,6)+P('M40 198H260L282 236H18Z',c)+G([...Array(9)].map((_,i)=>[62+i*22,210,0,15,5]).concat([...Array(8)].map((_,i)=>[66+i*24,221,0,17,5])))+S('M28 247H272',b,8),

      castle: () => P('M196 158H258V254H196Z',c)+P('M184 158L227 100L270 158Z',red)+P('M66 118H184V254H66Z',b)+P('M46 118L125 32L204 118Z',c)+S('M125 34V8',pale,5)+F('M127 6L158 15L127 24Z',red)+
        S('M66 146H184M66 174H184M66 202H184',cut,5)+[132,160,188].map((y,i)=>C(82,y,6,i==1?red:w)+G([[132,y,0,64,6]])).join('')+F('M106 254V232A19 19 0 0 1 144 232V254Z',k)+
        G([[106,84,-48,30,5],[126,68,-48,34,5],[128,98,-48,44,5],[152,98,-48,30,5],[176,106,-48,18,4],[84,106,-48,24,5],[224,132,-54,26,4],[214,186,0,20,5],[240,186,0,20,5],[227,204,0,24,5],[214,222,0,20,5],[240,222,0,20,5]])+S('M36 262H278',c,7),

      sun: () => '<g transform="translate(12 4) scale(.92)">'+[...Array(12)].map((_,i)=>ray(i)).join('')+C(150,150,66,b,7)+F('M150 84A66 66 0 0 1 150 216C164 192 146 174 158 150C146 128 160 106 150 84Z',c)+S('M150 87C160 106 146 128 158 150C146 174 164 192 150 213',cut,4.5)+S('M108 142C116 130 128 130 136 142M168 142C176 130 188 130 196 142',k,7)+S('M118 172C132 194 168 194 182 172',k,7)+C(108,166,8,red)+C(192,166,8,b)+G([[104,118,-34,28,5],[116,106,-26,24,4],[196,118,34,28,5],[184,106,26,24,4]])+'</g>',

      dancer: () => limb('M150 118L104 128L92 80',b,19)+limb('M144 180L100 206L62 246',c,28)+limb('M150 180L194 206L184 254',c,28)+limb('M148 122L146 174',red,42)+limb('M156 118L200 104L226 66',b,19)+C(158,74,23,b,6)+P('M132 72C130 40 182 38 184 66L214 70C212 78 200 80 184 78Z',pale,5)+S('M58 252L38 240M184 262H212',pale,17)+
        G([[128,196,150,34,6],[98,218,136,40,6],[82,236,134,26,5],[176,194,30,34,6],[194,222,98,36,6],[138,140,80,36,5],[152,150,84,40,5],[160,132,80,26,4],[158,58,6,26,4]])+S('M34 96C30 120 34 142 44 158M262 118C268 140 264 162 254 176',c,6),

      mountains: () => C(224,64,28,pale)+F('M214 40A26 26 0 0 0 232 90A28 28 0 1 1 214 40Z',c)+P('M10 236L112 70L150 128L186 92L290 236Z',b)+F('M112 70L90 106L108 118L120 102L136 112L128 96ZM186 92L170 108L184 120L200 112Z',pale)+
        G([[92,142,122,52,7],[76,170,122,56,7],[112,150,112,48,6],[108,190,108,56,7],[140,168,70,46,6],[150,200,66,50,6],[186,150,82,48,6],[206,168,60,50,7],[226,190,56,48,6],[184,200,80,50,6],[60,206,122,44,6],[250,216,54,30,5]])+fir(52,226,.8)+fir(96,232,1)+fir(222,230,.95)+fir(262,232,.7)+S('M12 260H288',c,7)
    };
    return { dragon, things };
  }

  const text = s => String(s).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');
  const svg = (box, o, label, inner) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}"${o.fit === 'cover' ? ' preserveAspectRatio="xMidYMin slice"' : ''} ` +
    (label ? `role="img" aria-label="${text(label)}"` : 'aria-hidden="true"') + `>${inner}</svg>`;

  const STEP = 365, HEIGHT = 420, DROP = [0, 110, 40, 150, 75, 130], SPROUT = 225;
  function dragon(o = {}) {
    let n = parseInt(o.heads, 10);
    n = Math.max(o.sprout ? 0 : 1, Math.min(12, isNaN(n) ? 1 : n));
    const total = n + (o.sprout ? 1 : 0), draw = pen(o.colors).dragon, top = n ? 0 : SPROUT;
    let inner = '';
    for (let i = 0; i < total; i++) inner += `<g transform="translate(${i * STEP} ${i < n ? DROP[i % DROP.length] : SPROUT})">${draw(i === 0 && n > 0 && !!o.specs, !!o.simple)}</g>`;
    return svg(`0 ${top} ${380 + (total - 1) * STEP} ${HEIGHT - top}`, o, o.label || (n === 0 ? 'A new dragon head coming up out of the ground' :
      'A smiling dragon with ' + (n === 1 ? 'one head' : n + ' heads') + (o.sprout ? ', and another one growing' : '')), inner);
  }
  // How far each drawing moves down so that all of them stand on the same line, 265 from the top. The sun floats.
  const STAND = { sneaker: 13.5, keyboard: 21.5, laptop: 14.5, mountains: 2, dancer: -5, balaur: 12 };
  function art(name, o = {}) {
    const things = pen(o.colors).things;
    if (!things[name]) throw new Error('Basm has no drawing called "' + name + '". It has: ' + Object.keys(things).join(', '));
    const y = STAND[name] || 0;
    return svg('0 0 300 280', o, o.label, y ? `<g transform="translate(0 ${y})">${things[name]()}</g>` : things[name]());
  }

  const api = { dragon, art, names: Object.keys(pen().things) };
  if (typeof module === 'object' && module.exports) module.exports = api; else root.Basm = api;

  if (typeof customElements === 'undefined' || customElements.get('basm-figure')) return;
  const element = (attributes, draw) => class extends HTMLElement {
    static get observedAttributes() { return attributes; }
    connectedCallback() { this.innerHTML = draw(this); }
    attributeChangedCallback() { if (this.isConnected) this.innerHTML = draw(this); }
  };
  customElements.define('basm-figure', element(['heads', 'specs', 'sprout', 'simple', 'fit', 'label'], e => dragon({ heads: e.getAttribute('heads'),
    specs: e.hasAttribute('specs'), sprout: e.hasAttribute('sprout'), simple: e.hasAttribute('simple'), fit: e.getAttribute('fit'), label: e.getAttribute('label') })));
  customElements.define('basm-art', element(['name', 'label'], e => art(e.getAttribute('name'), { label: e.getAttribute('label') })));
})(typeof globalThis !== 'undefined' ? globalThis : this);
