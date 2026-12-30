import { TARAMA_ALANLARI, taramaDenetimi, taramaEkrani } from '/cekirdek/tarama.js';

export default {
  ad: 'Depolama & Bulut',
  simge: 'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6',
  sira: 12,
  bilgi: {
    ne: 'Ham JSON disk yazma risklerini, SQLite WAL ve transaction eksiklerini, N+1 veritabanı sorgularını, SELECT * / limitsiz sorguları, bulutta geçici diske veri yazma ve zarif kapanış (SIGTERM) eksiklerini tarar.',
    alan: ['STR', 'CLD'],
    sonuc: 'Çökme anında veri kaybına ve veritabanı kilitlenmesine yol açan depolama kararlarını üretim öncesinde yakalar.',
  },
  alanlar: {
    klasor: { ne: 'Depolama, veritabanı ve bulut dayanıklılığı taranacak proje klasörü.' },
    ...TARAMA_ALANLARI,
  },
  tamDenetim: taramaDenetimi,
  ekran: (k) => taramaEkrani(k, {
    bolumler: [
      ['json', 'JSON & Atomik Yazma', { ne: 'Doğrudan .json üzerine ham yazma (çökme bozulması) ve döngü/istek içi JSON yazma darboğazlarını tarar.', alan: ['STR'] }],
      ['sql', 'SQLite & SQL Veritabanı', { ne: 'SQLite WAL/busy_timeout eksikliği, N+1 döngü içi sorgular, transaction dışı çoklu yazma, SELECT * ve limitsiz sorguları tarar.', alan: ['STR'] }],
      ['bulut', 'Bulut & 12-Factor', { ne: 'Konteyner/bulut ortamında geçici diske veri yazma, SIGTERM zarif kapanış eksikliği ve sabit localhost bağlantılarını tarar.', alan: ['CLD'] }],
    ],
    bos: { baslik: 'Depolama, SQL & Bulut taramasına hazır', metin: 'Proje klasörünü seç ve Tara düğmesine bas. JSON bozulma riskleri, N+1 sorgular ve bulut depolama eksikleri listelenir.' },
  }),
};
