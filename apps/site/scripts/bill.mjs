// The bill of the home page's story: from a dentist who doesn't exist, for a family who doesn't
// either. Printed as a PDF for the Inbox to read, and as a picture for the page.

const day = (offset) => new Date(Date.now() + offset * 86_400_000);
const long = (d) =>
  d.toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });

export const bill = () => `<!doctype html><meta charset="utf-8"><style>
@page { size: A4; margin: 0 }
* { box-sizing: border-box; margin: 0 }
body { width: 794px; height: 1123px; padding: 72px 76px; background: #fdfcf9; color: #23303a;
  font: 15px/1.55 "Avenir Next", "Helvetica Neue", Arial, sans-serif }
header { display: flex; justify-content: space-between; align-items: flex-start }
.name { font-size: 27px; font-weight: 600; color: #1d5f6e; letter-spacing: -.01em }
.to { margin: 68px 0 54px }
h1 { font-size: 23px; font-weight: 600; margin-bottom: 6px }
dl { display: grid; grid-template-columns: 130px 1fr; margin-bottom: 38px }
dt { color: #64727c }
table { width: 100%; border-collapse: collapse }
th { text-align: left; font-weight: 500; color: #64727c; padding: 8px 0; border-bottom: 1.5px solid #23303a }
td { padding: 13px 0; border-bottom: 1px solid #dcdfdc }
td:last-child, th:last-child { text-align: right; font-variant-numeric: tabular-nums }
.total td { font-size: 20px; font-weight: 600; border: 0; padding-top: 20px }
.pay { margin-top: 74px; padding-top: 26px; border-top: 1.5px dashed #a8b1b3; display: flex; justify-content: space-between }
</style><body>
<header><div><p class="name"><span data-mark="from">Lakeside Dental</span></p><p>Dr Helen Marsh</p></div>
<div>4 Quay Street<br>1800 Vevey<br>+41 21 555 02 20</div></header>
<p class="to">Emma Baker<br>12 Orchard Lane<br>1800 Vevey</p>
<h1>Invoice 2026-1184</h1>
<dl><dt>Date</dt><dd>${long(day(-3))}</dd><dt>Patient</dt><dd><span data-mark="person">Leo Baker</span></dd><dt>Pay by</dt><dd><span data-mark="due">${long(day(24))}</span></dd></dl>
<table><tr><th>Treatment</th><th>CHF</th></tr>
<tr><td>Yearly check-up</td><td>65.00</td></tr>
<tr><td>Cleaning</td><td>58.00</td></tr>
<tr><td>Two X-rays</td><td>25.00</td></tr>
<tr class="total"><td>Total to pay</td><td><span data-mark="amount">148.00</span></td></tr></table>
<div class="pay"><div>Account<br>CH93 0076 2011 6238 5295 7</div><div>Payable to<br>Lakeside Dental, 1800 Vevey</div></div>
</body>`;
