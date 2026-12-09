# 🚀 yt-dlp GUI v1.1.0 (Windows) 
🟢 ***Update:*** 09/12/2026
> <small>***Rimozione miniatura padre***: ora la scheda Playlist mostra solo i singoli video selezionabili con la sua miniatura, nascondendo le anteprime generali che prima riducevano spazio.</small>
---

 
Prima release ufficiale e definitiva dell'interfaccia desktop per Windows progettata per semplificare il download di contenuti multimediali senza dover usare il terminale.

Interfaccia desktop leggera, veloce e moderna per **yt-dlp**, sviluppata con **Rust**, **Tauri v2** e **Svelte 5**.  
Progettata per offrire il massimo controllo su formati video/audio, playlist, tagli temporali e flussi web senza dover usare la riga di comando.

---

## 📸 Screenshot
<img width="929" height="786" alt="Screenshot_1" src="https://github.com/user-attachments/assets/abe2b09b-06e0-4f69-aad0-5365eb71a440" />
<img width="929" height="783" alt="Screenshot_2" src="https://github.com/user-attachments/assets/46cb678f-6ae7-44c4-850f-ddb6a9f92f4a" />
<img width="928" height="784" alt="Screenshot_3" src="https://github.com/user-attachments/assets/750b0c0b-30a5-4bca-916a-bbddcd3251d5" />
<img width="928" height="783" alt="Screenshot_4" src="https://github.com/user-attachments/assets/381cf690-2fcf-4da2-8eba-45e71d65d3dc" />
<img width="927" height="781" alt="Screenshot_5" src="https://github.com/user-attachments/assets/94212028-ff2f-4af2-8996-cb8d04f53512" />
<img width="928" height="783" alt="Screenshot_6" src="https://github.com/user-attachments/assets/d8069741-c646-433d-898e-5edf9b8314a5" />
<img width="927" height="785" alt="Screenshot_7" src="https://github.com/user-attachments/assets/be6568a3-941c-48d8-a666-16cc804cdda0" />
<img width="929" height="785" alt="Screenshot_8" src="https://github.com/user-attachments/assets/403d52d8-4bc2-40c4-a3f6-02ff72626f67" />


---

## ✨ Funzionalità Principali

### 📥 Download Video & Audio Multilink
* **Coda multipla**: incolla uno o più link (uno per riga) da YouTube, Vimeo, TikTok, Instagram e centinaia di altri siti supportati da `yt-dlp`.
* **Anteprima automatica**: recupera in automatico miniature, titolo, canale e durata non appena incolli gli URL.
* **✂ Pulisci link**: Converte il link di una playlist o di un mix (es. rimuovendo i parametri `&list=` o `index=`) nell'URL diretto del singolo brano o video
 e permette il ripristino.
* **Formati Video**:
  * **MP4 Compatibile (`H.264 / AAC`)**: massima compatibilità con Smart TV, smartphone, editor video e player standard.
  * **MP4 / MKV Alta Qualità (`AV1 / VP9 / H.264`)**: qualità massima fino a **8K (4320p)** e **4K (2160p)**.
  * **Modalità ibrida (`MP4 + MP3` / `MKV + MP3`)**: scarica il video ed estrae automaticamente anche la traccia audio MP3 separata.
* **Solo Audio**: estrazione diretta in **MP3** (128 / 192 / 320 kbps), **M4A (AAC)**, **OPUS**, **FLAC** (lossless) e **WAV**.
* **Metadati e Copertine**: incorpora automaticamente thumbnail e tag ID3/metadati nei file scaricati.

### 📑 Gestione Avanzata delle Playlist
* **Estrazione automatica dei singoli video**: incollando il link di una playlist, l'app carica l'elenco completo dei video con miniatura, indice e durata.
* **Filtro selettivo**: scegli con un clic quali video mantenere o escludere prima di avviare il download (con pulsante *Seleziona / Deseleziona tutti*).
* **Organizzazione automatica**: salva i file in una cartella dedicata con il nome della playlist e numerazione progressiva (`01 - Titolo.ext`).

### ✂️ Download Sezioni / Taglio Temporale (`--download-sections`)
* **Scarica solo la parte che ti interessa**: specifica un intervallo temporale (`HH:MM:SS-HH:MM:SS`, es. `00:00:00-00:05:00`), fino alla fine (`00:10:00-inf`) oppure il nome esatto di un capitolo.
* **Taglio preciso al fotogramma**: opzione `--force-keyframes-at-cuts` attivabile con un clic per evitare schermate nere iniziali.

### 🕵️ Sniffer Flussi Web Integrato
* **Rilevamento stream in background**: apre una WebView invisibile e silenziosa per intercettare flussi diretti **HLS (`.m3u8`)**, **DASH (`.mpd`)**, **MP4** e **WebM** da pagine web, conservando automaticamente l'header `Referer` necessario per il download.

### 🕒 Cronologia Persistente
* Salvataggio automatico di tutti i download completati con miniatura, piattaforma, autore e durata.
* Azioni rapide su ogni elemento: **Apri nel browser (`↗`)**, **Copia URL**, **Aggiungi di nuovo alla coda (`+ Coda`)** o **Rimuovi**.

### 💻 Visualizzatore Codice Sorgente Integrato
* **Ispezione diretta nell'app**: scheda dedicata con syntax highlighting offline (`highlight.js` tema *Atom One Dark*) per consultare e copiare con un clic il codice reale dell'applicazione (`lib.rs`, `+page.svelte`, `Cargo.toml`, `tauri.conf.json`).

### ⚙️ Setup Automatico & Settaggi Salvati
* **Zero configurazione manuale**: al primo avvio scarica e configura automaticamente nella cartella locale (`%LOCALAPPDATA%`) tutti gli strumenti necessari:
  * `yt-dlp.exe`
  * `ffmpeg.exe` & `ffprobe.exe`
  * `deno.exe` (JavaScript runtime per l'estrazione avanzata)
  * `AtomicParsley.exe` (gestione copertine e metadati)
* **Aggiornamento automatico**: verifica e aggiorna `yt-dlp` e `Deno` in background.
* **Preferenze persistenti**: salva automaticamente formato predefinito, risoluzione, bitrate audio, preferenza traccia audio in **Italiano** e cartella di destinazione personalizzata.

---

## 🛠️ Stack Tecnologico

* **Backend**: Rust + [Tauri v2](https://v2.tauri.app/) + Tokio (gestione processi asincroni e streaming log UTF-8 in tempo reale)
* **Frontend**: Svelte 5 (Runes `$state`, `$derived`, `$effect`) + TypeScript + `highlight.js`
* **Motore Multimediale**: `yt-dlp`, `FFmpeg`, `FFprobe`, `Deno`, `AtomicParsley`

---
## 📥 Guida all'installazione

1. Scorri fino alla sezione **Assets** qui in basso e scarica l'installer per Windows (`.exe`).
2. Avvia il file scaricato e completa la procedura guidata.
3. All'apertura, attendi qualche istante il completamento della configurazione iniziale automatica dei motori multimediali.

## 📋 Requisiti di sistema

* **Sistema Operativo:** Windows 10 o Windows 11 (64-bit).
* **Componenti:** Microsoft Edge WebView2 (già presente di serie sulle versioni recenti di Windows).
> **Nota per Windows SmartScreen:** Trattandosi di un software indipendente privo di firma digitale commerciale, Windows potrebbe mostrare un avviso di sicurezza al primo avvio. Per procedere clicca su **Ulteriori informazioni** -> **Esegui comunque**.

---

## 🚀 Sviluppo

### Prerequisiti
* [Node.js](https://nodejs.org) (v18+) & [pnpm](https://pnpm.io)
* [Rust & Cargo](https://rust-lang.org)
* Dipendenze di sistema per [Tauri v2 su Windows](https://tauri.app) (WebView2 & Visual Studio C++ Build Tools)

### Avvio in modalità sviluppo
```bash
# 1. Clona il repository
git clone https://github.com/leonia976/-ytdlp-gui_2.git
cd ytdlp-gui

# 2. Installa le dipendenze frontend
pnpm install

# 3. Avvia l'app Tauri in sviluppo
pnpm tauri dev
```

### Compilazione eseguibile / installer (Release)
```bash
pnpm tauri build
```
Gli installer (`.msi` e `.exe`) verranno generati in `src-tauri/target/release/bundle/`.

---
## Release

[📥 Scarica l'ultima versione (v1.1.0)](https://github.com/leonia976/ytdlp-gui_2/releases/tag/ytdlp-gui_2)

---

## 📁 Percorso Dati Locali (Windows)
* **Binari scaricati automaticamente**: `%LOCALAPPDATA%\com.al.ytdlp-gui\bin`
* **Cronologia download**: `%LOCALAPPDATA%\com.al.ytdlp-gui\history.json`

---
> [!NOTE]
> ❓ **Non verrà rilasciata una versione con lingue?**
> Se vorrete modificare,migliorare o ampliare il programma con lingue ecc. liberi di farlo nel repo .

## 📄 Licenza
Distribuito sotto licenza **MIT**. Consulta il file [`LICENSE`](https://github.com/leonia976/ytdlp-gui_2/blob/main/LICENSE) per maggiori informazioni.

## ⚠️ Note Legali
Questo software è sviluppato esclusivamente per uso personale ed educativo. Rispetta sempre i termini di servizio delle piattaforme e le leggi sul diritto d'autore vigenti nel tuo Paese.

