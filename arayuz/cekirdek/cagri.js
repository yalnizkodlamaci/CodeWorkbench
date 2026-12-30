// Rust tarafına giden tek yol. Yerel olmayan adreste onay ister, durdurulan işi arkada da durdurur.
import { sor } from './bilesen.js';
const { invoke, Channel } = window.__TAURI__.core;

export class Hata extends Error { constructor(e) { super(e?.mesaj ?? String(e)); this.kod = e?.kod ?? 'hata'; this.ek = e?.ek; } }

let sonNo = Date.now() % 1e6;
async function tekCagri(modul, is, veri, { ilerleme, belirtec }) {
  if (belirtec?.aborted) throw new Hata({ kod: 'iptal', mesaj: 'İşlem durduruldu.' });
  const no = ++sonNo, kanal = new Channel(), dur = () => invoke('durdur', { no });
  let gelen = 0, geldi = () => {};
  kanal.onmessage = (m) => { ilerleme?.(m); gelen++; geldi(); };
  belirtec?.addEventListener('abort', dur);
  try {
    const [n, sonuc] = await invoke('cagir', { no, modul, is, veri, kanal });
    if (gelen < n) await new Promise((r) => { const s = setTimeout(r, 2500); geldi = () => { if (gelen >= n) { clearTimeout(s); r(); } }; });
    return sonuc;
  } catch (e) { throw new Hata(e); } finally { belirtec?.removeEventListener('abort', dur); }
}

const verilen = new Set(), soruluyor = new Map();
function izinSor(hostlar, soru) {
  const ad = hostlar.join();
  if (!soruluyor.has(ad)) soruluyor.set(ad, sor(soru).then(async (evet) => { if (evet) for (const h of hostlar) { await tekCagri('cekirdek', 'izin_ver', h, {}); verilen.add(h); } return evet; }).finally(() => soruluyor.delete(ad)));
  return soruluyor.get(ad);
}
const seninMi = (host) => izinSor([host], { baslik: `${host} sana mı ait?`, metin: 'Bu adres yerel bilgisayarında değil. Yalnızca kendi sunucuna veya yük testi iznin olan bir adrese istek gönder.', evet: 'Onaylıyorum, devam et' });
export const izinAl = async (hostlar, soru) => hostlar.every((h) => verilen.has(h)) || izinSor(hostlar, soru);

export async function cagir(modul, is, veri = null, secenek = {}) {
  for (;;) {
    try { return await tekCagri(modul, is, veri, secenek); } catch (e) {
      if (e.kod !== 'izin' || secenek.sorma || !await seninMi(e.ek.host)) {
        if (e.kod === 'izin' && !secenek.sorma) throw new Hata({ kod: 'iptal', mesaj: `${e.ek.host} için onay verilmedi.` });
        throw e;
      }
    }
  }
}
