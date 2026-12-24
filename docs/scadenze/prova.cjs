// Prova della logica: node docs/scadenze/prova.cjs
const assert = require("node:assert"), fs = require("node:fs"), vm = require("node:vm");
const src = fs.readFileSync(__dirname + "/index.html", "utf8").match(/<script id="logica">([\s\S]*?)<\/script>/)[1];
const L = vm.runInNewContext(src + ";({shift,payments,all,sum,next,paid,active,cents,clean,csv,ics,readEmail,findDate})", { TextDecoder, crypto, atob, Uint8Array });
const eq = (a, b) => assert.deepStrictEqual(JSON.parse(JSON.stringify(a)), b);
const it = x => L.clean({ type: "sub", name: "X", amount: 1000, every: 1, unit: "m", start: "2026-01-31", ...x });

eq(L.payments(it(), "2026-01-01", "2026-04-30").map(p => p.d), ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30"]);
eq(L.shift("2024-02-29", 12, "m"), "2025-02-28");
eq(L.shift("2026-12-28", 1, "w"), "2027-01-04");
eq(L.payments(it({ end: "2026-03-31" }), "2026-01-01", "2026-12-31").length, 2);
const r = it({ type: "inst", count: 3, start: "2026-01-10" });
eq([L.paid(r, "2026-02-10"), L.active(r, "2026-02-10"), L.active(r, "2026-03-10"), L.active(r, "2026-03-11")], [1, true, true, false]);
eq(L.next(it({ start: "2030-05-01" }), "2026-01-01").d, "2030-05-01");
eq(L.next(it({ every: 12, start: "2020-05-01" }), "2026-05-02").d, "2027-05-01");

for (const [s, v] of [["1.234,56", 123456], ["1,234.56", 123456], ["12,9", 1290], ["12", 1200], ["1.234", 123400], ["0", null], ["-5", null], ["abc", null], ["1,2,3", null], ["0,29", 29]]) eq([s, L.cents(s)], [s, v]);
for (const x of [{ start: "2026-02-30" }, { amount: 1.5 }, { every: 0 }, { name: " " }, { type: "inst", count: 1 }, { start: "0001-01-01" }]) eq(it(x), null);
eq([it({ url: "javascript:alert(1)" }).url, it({ id: '"><b>' }).id.length], ["", 36]);

assert(L.csv([it({ name: '=1+"a"' })], "2026-01-01").includes(`"'=1+""a"""`));
const cal = L.ics([it({ name: "Caffè, tè; 🎬".repeat(4) })], "2026-01-31", 3, c => c + " €");
assert(cal.split("\r\n").every(l => Buffer.byteLength(l) <= 75) && cal.includes("TRIGGER:-P3D") && cal.replace(/\r\n /g, "").includes("Caffè\\, tè\\;"));

const mail = s => L.readEmail(Buffer.from(s).toString("latin1"), "2026-12-24"), pick = (m, ...k) => k.map(x => m[x]);
eq(pick(mail("Hai pagato 12,99 € EUR a Cinema Srl.\n3 dicembre 2026"), "type", "name", "amount", "currency", "start"), ["sub", "Cinema Srl", 1299, "EUR", "2026-12-03"]);
eq(pick(mail("Rata 2 di 3\nImporto\n33,25 €\nCommerciante: Negozio\n10/12/2026"), "type", "name", "amount", "count", "start"), ["inst", "Negozio", 3325, 3, "2026-11-10"]);
const eml = `From: =?UTF-8?Q?Caff=C3=A8_Club?= <a@b.it>\r\nSubject: Ricevuta\r\nDate: Wed, 02 Dec 2026 10:00:00 +0100\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary="x"\r\n\r\n--x\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n${Buffer.from("<style>p{}</style><table><tr><td>Subtotale</td><td>€ 40,98</td></tr><tr><td>Totale</td><td>€&nbsp;49,99</td></tr></table><p>Abbonamento annuale</p>").toString("base64")}\r\n--x--\r\n`;
eq(pick(mail(eml), "name", "amount", "every", "start"), ["Caffè Club", 4999, 12, "2026-12-02"]);
eq(pick(mail("You sent $9.99 USD to Music Inc\nDec 5, 2026"), "name", "amount", "currency", "start"), ["Music Inc", 999, "USD", "2026-12-05"]);
eq(mail("Ciao, ci vediamo domani"), null);
console.log("ok");
