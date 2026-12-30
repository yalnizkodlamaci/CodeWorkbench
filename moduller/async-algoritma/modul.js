import { TARAMA_ALANLARI, taramaDenetimi, taramaEkrani } from '/cekirdek/tarama.js';

export default {
  ad: 'Async & Algoritma',
  simge: 'M13 2L4 14h7l-1 8 9-12h-7l1-8z',
  sira: 11,
  bilgi: {
    ne: 'Deadlock, thread-pool boğulması, döngü içi sıralı await, timeout eksikliği gibi eşzamanlılık sorunlarını ve O(n²)/O(n³) iç içe döngü, doğrusal arama, döngüde regex/sort gibi algoritmik darboğazları bulur.',
    alan: ['ASY', 'ALG'],
    sonuc: 'Döngü sınırlarını süslü ayraç ve Python girintisiyle gerçek blok olarak analiz eder; yorum ve metin içlerinden yanlış alarm üretmez.',
  },
  alanlar: {
    klasor: { ne: 'Async ve algoritmik karmaşıklık analizi yapılacak proje klasörü.' },
    ...TARAMA_ALANLARI,
  },
  tamDenetim: taramaDenetimi,
  ekran: (k) => taramaEkrani(k, {
    bolumler: [
      ['async', 'Async & Eşzamanlılık', { ne: 'async void, .Result/.Wait() deadlock, döngü içi await, timeout eksik HTTP çağrıları ve bloklayıcı senkron I/O kurallarını tarar.', alan: ['ASY'] }],
      ['algo', 'Algoritma & O(n²) / O(n³)', { ne: 'İç içe döngü derinliği, döngüde .includes/.find/.Contains doğrusal araması, döngüde Regex derleme, shift/unshift ve sort kurallarını tarar.', alan: ['ALG'] }],
    ],
    bos: { baslik: 'Async & Algoritma taramasına hazır', metin: 'Proje klasörünü seç ve Tara düğmesine bas. Deadlock riskleri, boşa düşen async çağrılar ve O(n²) döngüler çıkar.' },
  }),
};
