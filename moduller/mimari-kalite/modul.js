import { TARAMA_ALANLARI, taramaDenetimi, taramaEkrani } from '/cekirdek/tarama.js';

export default {
  ad: 'Mimari & Kod Sağlığı',
  simge: 'M12 3l9 4.5-9 4.5-9-4.5L12 3zM3 12l9 4.5 9-4.5M3 16.5L12 21l9-4.5',
  sira: 13,
  bilgi: {
    ne: 'God File (>650 satır), God Function (>110 satır), derin iç içelik, çok parametreli imzalar, boş catch blokları, gerçek dairesel import grafı (DFS), /health uç noktası ve test/linter kapısı eksiklerini analiz eder.',
    alan: ['ARC', 'OBS', 'TST'],
    sonuc: 'Proje büyüdükçe spagetti koda ve bakımı zor monolitlere dönüşmeyi engelleyen yapısal metrikleri çıkarır.',
  },
  alanlar: {
    klasor: { ne: 'Mimari, gözlemlenebilirlik ve test kapısı taranacak proje klasörü.' },
    ...TARAMA_ALANLARI,
  },
  tamDenetim: taramaDenetimi,
  ekran: (k) => taramaEkrani(k, {
    bolumler: [
      ['yapi', 'Yapı & Karmaşıklık', { ne: 'God file, God function, derin iç içelik, 6+ parametre, boş catch ve dairesel modül importlarını tarar.', alan: ['ARC'] }],
      ['gozlem', 'Log & Sağlık Ucu', { ne: 'Yoğun yapılandırılmamış konsol çıktıları, TODO/FIXME birikimi ve sunucularda /health uç noktası eksikliğini tarar.', alan: ['OBS'] }],
      ['test', 'Test & Linter Kapısı', { ne: 'Projede test altyapısı ve .editorconfig / linter / CI kalite kapısı varlığını kontrol eder.', alan: ['TST'] }],
    ],
    bos: { baslik: 'Mimari & Kod Sağlığı taramasına hazır', metin: 'Proje klasörünü seç ve Tara düğmesine bas. Yapısal şişkinlik, dairesel bağımlılık ve gözlemlenebilirlik eksikleri çıkar.' },
  }),
};
