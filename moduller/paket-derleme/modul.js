import { TARAMA_ALANLARI, taramaDenetimi, taramaEkrani } from '/cekirdek/tarama.js';

export default {
  ad: 'Paket & Derleme',
  simge: 'M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3zM12 12l8-4.5M12 12v9M12 12L4 7.5',
  sira: 14,
  bilgi: {
    ne: 'Kilit dosyası (lockfile) eksiklerini, sabitsiz * / latest sürümlerini, ağır/eski kütüphaneleri, çakışan HTTP istemcilerini, 5 MB üstü büyük dosyaları ve derleme profili eksiklerini denetler.',
    alan: ['PKG'],
    sonuc: 'Bağımlılık şişkinliğini, beklenmeyen sürüm kırılmalarını ve gereksiz büyük çıktı boyutlarını erken yakalar.',
  },
  alanlar: {
    klasor: { ne: 'Paket ve derleme hijyeni incelenecek proje klasörü.' },
    ...TARAMA_ALANLARI,
  },
  tamDenetim: taramaDenetimi,
  ekran: (k) => taramaEkrani(k, {
    bolumler: [
      ['paket', 'Bağımlılık & Lockfile', { ne: 'package.json, Cargo.toml, requirements.txt içinde kilit dosyası, sabitsiz sürüm ve ağır/çift kütüphane denetimi yapar.', alan: ['PKG'] }],
      ['derleme', 'Derleme & .gitignore', { ne: 'Eksik .gitignore derleme klasörlerini ve Cargo release LTO/strip optimizasyonlarını kontrol eder.', alan: ['PKG'] }],
      ['boyut', 'Büyük Dosyalar (>5 MB)', { ne: 'Proje içinde dışlanmamış 5 MB üstü ikili ve veri dosyalarını yakalar.', alan: ['PKG'] }],
    ],
    bos: { baslik: 'Paket & Derleme taramasına hazır', metin: 'Proje klasörünü seç ve Tara düğmesine bas. Bağımlılık şişkinliği, lockfile ve derleme eksikleri çıkar.' },
  }),
};
