// Test delle funzioni del Universal Developer Hub (js_tools2.js), eseguiti con Node.js se c'è.
const fs=require('fs'), vm=require('vm'); const U=require('path').join(__dirname,'..','src','ui');
const ctx={console, TextEncoder, TextDecoder, crypto: require('crypto').webcrypto, atob, btoa, URL, BigInt, document:{getElementById:()=>null}};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(U+'/js_p12.js','utf8')+'\n'+fs.readFileSync(U+'/js_tools2.js','utf8')+'\nthis.R={rxTest,rxReplace,textDiff,jsonSchema,jsonDiff,jsonPath,yamlParse,yamlDump,sqlCheck,csvToSql,jsonToSql,curlParse,reqToCode,urlParts,jwtDecode,jwtVerifyHmac,hmacHex,md5,uuid7,mockData,cronNext,cronDescribe,mimeLookup,colorFormats,contrastRatio,contrastGrade,cssMinify,cssFormat,htmlMinify,jsSafeMinify,baseConvert,gitignoreFor,openApiOps};', ctx);
const R=ctx.R; let fail=0; const eq=(a,b,m)=>{const A=JSON.stringify(a),B=JSON.stringify(b); if(A!==B){fail++;process.exitCode=1;console.log('FALLITO',m,'\n got',A,'\n exp',B);} };
(async()=>{
eq(R.rxTest('(\\d+)-(?<n>\\w)','g','a 12-x b 3-y').map(m=>[m.text,m.groups[0],m.named.n]),[['12-x','12','x'],['3-y','3','y']],'rx');
eq(R.rxReplace('o','g','foo','0'),'f00','rxrep');
eq(R.textDiff('a\nb\nc','a\nB\nc').text,'  a\n- b\n+ B\n  c','diff');
eq(R.jsonSchema({a:1,b:[{x:'s'}]}).properties.b.items.properties.x.type,'string','schema');
eq(R.jsonDiff({a:1,b:2,c:[1]},{a:1,b:3,d:4,c:[1,2]}),['~ $.b: 2 → 3','+ $.c[1]: 2','+ $.d: 4'],'jdiff');
const store={store:{book:[{t:'A',p:8},{t:'B',p:12},{t:'C',p:5}],bike:{p:19}}};
eq(R.jsonPath(store,'$.store.book[*].t'),['A','B','C'],'jp1');
eq(R.jsonPath(store,'$..p'),[8,12,5,19],'jp2');
eq(R.jsonPath(store,'$.store.book[?(@.p < 10)].t'),['A','C'],'jp3');
eq(R.jsonPath(store,'$.store.book[-1:].t'),['C'],'jp4');
eq(R.jsonPath(store,"$['store']['bike']"),[{p:19}],'jp5');
const y=`# config
nome: LoneCode
versione: 0.2
attivo: true
vuoto:
lista:
  - uno
  - 2
  - chiave: val
    altra: "x: y"
mappa:
  a: 1
  b: [1, 2, "tre"]
  c: {x: 1, y: no}
testo: |
  riga1
  riga2
piegato: >
  a
  b
`;
const yv=R.yamlParse(y);
eq(yv,{nome:'LoneCode',versione:0.2,attivo:true,vuoto:null,lista:['uno',2,{chiave:'val',altra:'x: y'}],mappa:{a:1,b:[1,2,'tre'],c:{x:1,y:'no'}},testo:'riga1\nriga2\n',piegato:'a b\n'},'yaml');
eq(R.yamlParse(R.yamlDump(yv)),yv,'yaml roundtrip');
try{R.yamlParse('a: 1\n  b: 2');fail++;process.exitCode=1;console.log('FALLITO yaml err');}catch(e){ if(!/riga 2/.test(e.message)){fail++;process.exitCode=1;console.log('FALLITO yaml msg',e.message);} }
try{R.yamlParse('a:\n\t- 1');fail++;process.exitCode=1;}catch(e){}
eq(R.sqlCheck("SELECT * FROM t WHERE (a = 'x';").ok,false,'sql1');
eq(R.sqlCheck("select a from t; update t set a=1 where id=2;").ok,true,'sql2');
eq(R.sqlCheck("delete from t").issues.length,1,'sql3');
eq(R.csvToSql('id,nome,prezzo\n1,Ada,2.5\n2,"O\'Neil",3','prodotti'),"CREATE TABLE prodotti (\n  id INTEGER,\n  nome TEXT,\n  prezzo REAL\n);\n\nINSERT INTO prodotti (id, nome, prezzo) VALUES (1, 'Ada', 2.5);\nINSERT INTO prodotti (id, nome, prezzo) VALUES (2, 'O''Neil', 3);\n",'csvsql');
eq(R.jsonToSql('[{"a":1,"b":true},{"a":2,"c":"x"}]','t').split('\n')[0],'CREATE TABLE t (','jsonsql');
const c=R.curlParse(`curl -X POST 'https://api.x.it/v1/u?a=1' \\\n -H 'Content-Type: application/json' -H "Authorization: Bearer abc" -d '{"n":"Ada"}'`);
eq([c.method,c.url,c.headers.length,c.body],['POST','https://api.x.it/v1/u?a=1',2,'{"n":"Ada"}'],'curl');
eq(R.curlParse('curl -u ada:pw example.com').headers[0],['Authorization','Basic YWRhOnB3'],'curl2');
const f=R.reqToCode(c,'fetch'); if(!/JSON.stringify\(\{/.test(f)||!/"Authorization": "Bearer abc"/.test(f)){fail++;process.exitCode=1;console.log('FALLITO fetch',f);}
if(!/json=\{"n": ?"Ada"\}/.test(R.reqToCode(c,'python').replace(/\s/g,' '))){fail++;process.exitCode=1;console.log('FALLITO py',R.reqToCode(c,'python'));}
eq(R.urlParts('https://a.b:8080/x%20y?q=1&r=2#f').query,[['q','1'],['r','2']],'url');
const tok='eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c';
eq(R.jwtDecode(tok).payload.name,'John Doe','jwt');
eq(await R.jwtVerifyHmac(tok,'your-256-bit-secret'),true,'jwt verify');
eq(await R.jwtVerifyHmac(tok,'altro'),false,'jwt verify2');
eq(await R.hmacHex('SHA-256','key','The quick brown fox jumps over the lazy dog'),'f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8','hmac');
eq(R.md5(''),'d41d8cd98f00b204e9800998ecf8427e','md5a'); eq(R.md5('The quick brown fox jumps over the lazy dog'),'9e107d9d372bb6826bd81d3542a419d6','md5b'); eq(R.md5('città'),require('crypto').createHash('md5').update('città').digest('hex'),'md5c');
const u7=R.uuid7(1700000000000); eq(/^018bcfe5-6800-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(u7),true,'uuid7 '+u7);
const md=R.mockData('nome: nome\neta: intero(18, 30)\nok: booleano',5,42); eq(md.length,5,'mock'); eq(md.every(r=>r.eta>=18&&r.eta<=30),true,'mock range'); eq(JSON.stringify(R.mockData('n: nome',3,7)),JSON.stringify(R.mockData('n: nome',3,7)),'mock seed');
const nx=R.cronNext('*/15 9-17 * * 1-5',new Date(2026,11,11,17,50).getTime(),3); eq(nx.map(d=>[d.getDay(),d.getHours(),d.getMinutes()]),[[1,9,0],[1,9,15],[1,9,30]],'cron next');
eq(R.cronDescribe('0 8 * * 1'),'Alle 08:00, di lunedì.','cron desc');
eq(R.cronNext('@daily',new Date(2026,0,1,10).getTime(),1)[0].getDate(),2,'cron macro');
eq(R.mimeLookup('.png'),[['png','image/png']],'mime');
eq(R.colorFormats('#f80').hsl,'hsl(32, 100%, 50%)','color'); eq(R.contrastRatio('#000','#fff'),21,'contrast'); eq(R.contrastGrade(4.6).aaNormal,true,'grade');
eq(R.cssMinify('a  {  color : red ; /* c */ }\n b > c { x: "a  b" }'),'a{color:red}b>c{x:"a  b"}','cssmin');
eq(R.cssFormat('a{color:red;margin:0}'),'a {\n  color: red;\n  margin: 0;\n}\n','cssfmt');
eq(R.htmlMinify('<div>  <!-- x -->  <p> a </p>\n<pre>  x\n y</pre></div>'),'<div><p> a </p><pre>  x\n y</pre></div>','htmlmin');
const js='// c\nconst a = "http://x" // y\nlet r = /a\\/\\/b/g; /* z */\nreturn a\n\n  + 1';
eq(R.jsSafeMinify(js),'const a = "http://x"\nlet r = /a\\/\\/b/g;\nreturn a\n+ 1\n','jsmin');
eq(R.baseConvert('255'),{dec:'255',hex:'0xff',bin:'0b11111111',oct:'0o377'},'base'); eq(R.baseConvert('-0x10').dec,'-16','base2');
eq(R.gitignoreFor(['Rust']),'# Rust\ntarget/\n**/*.rs.bk\n','gi');
eq(R.openApiOps('{"openapi":"3.0.0","info":{"title":"T"},"servers":[{"url":"https://api.t.it/"}],"paths":{"/u":{"get":{"summary":"lista"},"post":{}}}}').ops.map(o=>o.method+' '+o.url),['GET https://api.t.it/u','POST https://api.t.it/u'],'openapi');
console.log(fail? fail+' FALLITO':'tutto ok');
})();
