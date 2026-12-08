# 🚀 yt-dlp GUI v1.1.0 (Windows)

Prima release ufficiale e definitiva dell'interfaccia desktop per Windows progettata per semplificare il download di contenuti multimediali senza dover usare il terminale.

Interfaccia desktop leggera, veloce e moderna per **yt-dlp**, sviluppata con **Rust**, **Tauri v2** e **Svelte 5**.  
Progettata per offrire il massimo controllo su formati video/audio, playlist, tagli temporali e flussi web senza dover usare la riga di comando.

---

## 📸 Screenshot
<img width="600" height="508" alt="Screenshot_1_small" src="https://github.com/user-attachments/assets/cd6a00e3-7659-4b68-8747-89476f3ec4d0" />
<img width="600" height="506" alt="Screenshot_2_small" src="https://github.com/user-attachments/assets/27928980-c7c3-477f-ad38-aa360f803e9c" />
<img width="600" height="507" alt="Screenshot_3_small" src="https://github.com/user-attachments/assets/29b4720d-37b8-4c03-9269-f1077d0af786" />
<img width="600" height="506" alt="Screenshot_4_small" src="https://github.com/user-attachments/assets/69183870-cbc1-4dc8-8f66-b80c89c8c37d" />
<img width="600" height="506" alt="Screenshot_5_small" src="https://github.com/user-attachments/assets/4f8755bd-b089-4490-b0df-cb8a90966e66" />
<img width="600" height="506" alt="Screenshot_6_small" src="https://github.com/user-attachments/assets/6beeb24d-cae0-4034-a4c4-605244ad5625" />
<img width="600" height="508" alt="Screenshot_7_small" src="https://github.com/user-attachments/assets/5a9a0c19-9896-462c-9b45-934e6b23ff2d" />
<img width="600" height="507" alt="Screenshot_8_small" src="https://github.com/user-attachments/assets/f500dbc7-9530-445d-a869-01c6eb3ea9e4" />

---

## ✨ Funzionalità Principali

### 📥 Download Video & Audio Multilink
* **Coda multipla**: incolla uno o più link (uno per riga) da YouTube, Vimeo, TikTok, Instagram e centinaia di altri siti supportati da `yt-dlp`.
* **Anteprima automatica**: recupera in automatico miniature, titolo, canale e durata non appena incolli gli URL.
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
Distribuito sotto licenza **MIT**. Consulta il file `LICENSE` per maggiori informazioni.

## ⚠️ Note Legali
Questo software è sviluppato esclusivamente per uso personale ed educativo. Rispetta sempre i termini di servizio delle piattaforme e le leggi sul diritto d'autore vigenti nel tuo Paese.

