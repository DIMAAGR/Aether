const fs=require("node:fs"),assert=require('node:assert/strict');
const html=fs.readFileSync("entrega/auditoria.html","utf8"),map={};
const document={getElementById(k){return map[k]??={value:k==='order'?'n':'',add(){},showModal(){},parentElement:{querySelector(){return {}}}}}};
class Option{}
eval(html.split('<script>')[1].split('</script>')[0]+
`for(let i=0;i<4;i++){
 choose(i);assert.equal(active.length,i===3?51:100);
 for(let row of active){showApp(row.pos);assert(el('body').innerHTML.includes(row.sha))}
 if(i<3){ assert.equal(merge(active).size,[608,675,675][i]);assert.equal(pass(active).length,[69,71,74][i]);assert.equal(merge(pass(active)).size,[534,616,618][i]);}
}
choose(0);el('filter').value='zero';render();assert(el('status').textContent.startsWith('37 '));
el('filter').value='';el('query').value='org.fossify.math';render();assert(el('status').textContent.startsWith('1 ')); console.log('OK: 4 cenários, 351 fichas, 2 filtros')`);
