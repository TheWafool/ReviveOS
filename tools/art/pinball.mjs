// pinball.mjs: draws the pinball table from the same walls the ball meets (rules/pinball.js).
import fs from "fs";
import vm from "vm";
const root = new URL("../../revive/desktop/", import.meta.url).pathname;
const R = vm.createContext({ Math, Object });
vm.runInContext(fs.readFileSync(root + "rules/pinball.js", "utf8").replace(".pragma library", ""), R);
const n = x => +x.toFixed(1);
const wall = R.WALLS.filter(w => !w.gate && !w.kick).map(w => `M${n(w.x1)} ${n(w.y1)}L${n(w.x2)} ${n(w.y2)}`).join("");
const arch = `M16 780V200A184 184 0 0 1 384 200V780z`;
const m = x => 372 - x;
const sling = f => `<path d="M${f(76)} 540L${f(76)} 608L${f(112)} 636z" fill="url(#sling)" stroke="#8BEAF4" stroke-width="5" stroke-linejoin="round"/><path d="M${f(83)} 562L${f(83)} 604L${f(103)} 620z" fill="none" stroke="#FFD25E" stroke-width="2.500" stroke-linejoin="round"/>`;
const star = (x, y, r, c, o = 1) => `<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" fill-opacity="${o}"/>`;
const pulse = "M16 470H96L112 448L130 470H146L166 350L196 560L218 430L230 470H262L276 452L290 470H356";
const arrows = [[60, 500], [312, 500]].map(([x, y]) => `<path d="M${x - 7} ${y}l7-11 7 11z" fill="#8BEAF4" fill-opacity=".55"/><path d="M${x - 7} ${y - 16}l7-11 7 11z" fill="#8BEAF4" fill-opacity=".3"/>`).join("");
fs.mkdirSync(root + "games/pinball", { recursive: true });
fs.writeFileSync(root + "games/pinball/table.svg", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 760" width="400" height="760"><defs>
<linearGradient id="wood" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#2D4A52"/><stop offset=".5" stop-color="#14292F"/><stop offset="1" stop-color="#2D4A52"/></linearGradient>
<linearGradient id="field" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1B2C6B"/><stop offset=".42" stop-color="#0E5670"/><stop offset="1" stop-color="#062029"/></linearGradient>
<radialGradient id="glow" cx="186" cy="262" r="170" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#FF5C6E" stop-opacity=".55"/><stop offset=".55" stop-color="#C22E6B" stop-opacity=".22"/><stop offset="1" stop-color="#C22E6B" stop-opacity="0"/></radialGradient>
<linearGradient id="sling" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1D8294"/><stop offset="1" stop-color="#0A3D49"/></linearGradient>
<linearGradient id="lane" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0A2027" stop-opacity="0"/><stop offset=".25" stop-color="#061A20"/><stop offset="1" stop-color="#04141A"/></linearGradient>
<radialGradient id="hole" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="#000"/><stop offset=".72" stop-color="#050D10"/><stop offset="1" stop-color="#36505A"/></radialGradient></defs>
<rect width="400" height="760" rx="10" fill="url(#wood)"/><path d="${arch}" fill="url(#field)"/><path d="${arch}" fill="url(#glow)"/>
<path d="M186 402C120 350 78 306 78 254c0-38 28-62 58-62 22 0 40 12 50 32 10-20 28-32 50-32 30 0 58 24 58 62 0 52-42 96-108 148z" fill="#E8384F" fill-opacity=".2" stroke="#FF8391" stroke-opacity=".55" stroke-width="2.500"/>
<path d="${pulse}" fill="none" stroke="#4DE3F2" stroke-opacity=".18" stroke-width="13" stroke-linejoin="round"/><path d="${pulse}" fill="none" stroke="#7DF0FB" stroke-opacity=".75" stroke-width="3" stroke-linejoin="round"/>
<path d="M357 200V760H384V200z" fill="url(#lane)"/>${arrows}
<path d="M186 752l-26-26h52z" fill="#E8384F" fill-opacity=".45"/>
${sling(x => x)}${sling(m)}
<circle cx="${R.HOLE.x}" cy="${R.HOLE.y}" r="${R.HOLE.r + 4}" fill="#FFD25E"/><circle cx="${R.HOLE.x}" cy="${R.HOLE.y}" r="${R.HOLE.r + 1}" fill="url(#hole)"/>
<path d="${wall}" fill="none" stroke="#04141A" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/><path d="${wall}" fill="none" stroke="#C3D8DD" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/><path d="${wall}" fill="none" stroke="#fff" stroke-opacity=".8" stroke-width="1.200" stroke-linecap="round"/>
<path d="M356 232L368 124" stroke="#FFD25E" stroke-width="2.500" stroke-linecap="round"/>
${R.POSTS.map(([x, y]) => star(x, y, 5, "#0B2A33") + star(x, y, 3.6, "#FF6B5E") + star(x - 1, y - 1.2, 1.2, "#FFD9D2")).join("")}
</svg>\n`);
const bumper = lit => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><radialGradient id="c" cx=".4" cy=".32" r=".75"><stop offset="0" stop-color="${lit ? "#FFFBE0" : "#FF9A8C"}"/><stop offset="1" stop-color="${lit ? "#FF9F2E" : "#C7253F"}"/></radialGradient></defs><circle cx="32" cy="35" r="28" fill="#021217" fill-opacity=".45"/><circle cx="32" cy="32" r="27.500" fill="#F3FAFB" stroke="#0B2A33" stroke-width="1.500"/><circle cx="32" cy="32" r="22" fill="none" stroke="${lit ? "#FFC93C" : "#19808F"}" stroke-width="3.500"/><circle cx="32" cy="32" r="16.500" fill="url(#c)" stroke="#0B2A33" stroke-width="1.200"/><path d="M20 32h7l3-7 5 14 3.500-7H44" fill="none" stroke="#fff" stroke-width="2.600" stroke-linejoin="round" stroke-linecap="round"/></svg>\n`;
fs.writeFileSync(root + "games/pinball/bumper.svg", bumper(false));
fs.writeFileSync(root + "games/pinball/bumper-lit.svg", bumper(true));
fs.writeFileSync(root + "games/pinball/ball.svg", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><defs><radialGradient id="b" cx=".36" cy=".3" r=".8"><stop offset="0" stop-color="#fff"/><stop offset=".35" stop-color="#D4DEE1"/><stop offset=".75" stop-color="#7C9198"/><stop offset="1" stop-color="#B9CBD0"/></radialGradient></defs><circle cx="10" cy="10" r="9.500" fill="url(#b)" stroke="#1C3138" stroke-width=".8"/></svg>\n`);
