<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import hljs from 'highlight.js/lib/core';
  import rust from 'highlight.js/lib/languages/rust';
  import xml from 'highlight.js/lib/languages/xml';
  import typescript from 'highlight.js/lib/languages/typescript';
  import ini from 'highlight.js/lib/languages/ini';
  import json from 'highlight.js/lib/languages/json';
  import 'highlight.js/styles/atom-one-dark.css';
  import pkg from '../../package.json';

  import rustSourceCode from '../../src-tauri/src/lib.rs?raw';
  import svelteSourceCode from './+page.svelte?raw';
  import cargoTomlCode from '../../src-tauri/Cargo.toml?raw';
  import tauriConfCode from '../../src-tauri/tauri.conf.json?raw';

  hljs.registerLanguage('rust', rust);
  hljs.registerLanguage('xml', xml);
  hljs.registerLanguage('typescript', typescript);
  hljs.registerLanguage('ini', ini);
  hljs.registerLanguage('json', json);


  interface SniffedStream {
    url: string;
    referer: string;
    stream_type: string;
  }

  interface HistoryItem {
    id: string;
    url: string;
    title: string;
    thumbnail: string;
    extractor: string;
    uploader: string;
    duration: string;
    format: string;
    timestamp: string;
  }

  interface VideoPreview {
    status: 'loading' | 'loaded' | 'error';
    title?: string;
    thumbnail?: string;
    extractor?: string;
    uploader?: string;
    duration?: string;
	dynamicRange?: string;
  }

  interface PlaylistVideoItem {
    index: number;
    id: string;
    title: string;
    url: string;
    duration: string;
    thumbnail: string;
    filesize: string;
    selected: boolean;
  }


  type TabName =
    | 'download'
    | 'playlist'
    | 'sections'
    | 'queue'
    | 'history'
    | 'settings'
    | 'source'
    | 'ytdlp_docs'
    | 'about';
  type SourceFileKey = 'rust' | 'svelte' | 'cargo' | 'tauri';

  let selectedSourceFile = $state<SourceFileKey>('rust');
  let copiedSource = $state(false);

  const sourceFilesMap: Record<SourceFileKey, { raw: string; lang: string }> = {
    rust: { raw: rustSourceCode, lang: 'rust' },
    svelte: { raw: svelteSourceCode, lang: 'xml' },
    cargo: { raw: cargoTomlCode, lang: 'ini' },
    tauri: { raw: tauriConfCode, lang: 'json' }
  };

  let highlightedCode = $derived.by(() => {
    const file = sourceFilesMap[selectedSourceFile];
    return hljs.highlight(file.raw, { language: file.lang }).value;
  });
  

  async function copySourceCode() {
    await navigator.clipboard.writeText(sourceFilesMap[selectedSourceFile].raw);
    copiedSource = true;
    setTimeout(() => (copiedSource = false), 2000);
  }

  let activeTab = $state<TabName>('download');
  // Cache in memoria per non ricaricare ogni volta da yt-dlp.exe
    let embedSubs = $state(false);
  let autoCookies = $state(false);
  let ytdlpInfoCache = $state<Record<string, string>>({});
  let ytdlpInfoSearch = $state('');
  let activeInfoFlag = $state<'--help' | '--list-extractors' | ''>('');
  let isLoadingYtdlpInfo = $state(false);
  let copiedInfoText = $state(false);
  let infoPreContainer: HTMLPreElement | undefined = $state();
  let rateLimit = $state('unlimited');
  // Testo grezzo attivo (preso dalla cache)
  let currentYtdlpRawInfo = $derived(activeInfoFlag ? ytdlpInfoCache[activeInfoFlag] || '' : '');
  let showLogs = $state(false);
  // Righe filtrate dalla ricerca
  let filteredYtdlpLines = $derived.by(() => {
    if (!currentYtdlpRawInfo) return [];
    const lines = currentYtdlpRawInfo.split(/\r?\n/);
    const query = ytdlpInfoSearch.trim().toLowerCase();
    if (!query) return lines;
    return lines.filter((line) => line.toLowerCase().includes(query));
  });

  // Funzione sicura per evidenziare la parola cercata in HTML
  function highlightSearchMatch(text: string, query: string): string {
    const escapedText = text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
    const cleanQuery = query.trim();
    if (!cleanQuery) return escapedText;

    const escapedQuery = cleanQuery.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const regex = new RegExp(`(${escapedQuery})`, 'gi');
    return escapedText.replace(
      regex,
      '<mark style="background: #a3e635; color: #000; padding: 0 2px; border-radius: 2px; font-weight: bold;">$1</mark>'
    );
  }

  let highlightedYtdlpHtml = $derived.by(() => {
    if (filteredYtdlpLines.length === 0) return '';
    return highlightSearchMatch(filteredYtdlpLines.join('\n'), ytdlpInfoSearch);
  });

  async function loadYtdlpInfo(flag: '--help' | '--list-extractors') {
    activeInfoFlag = flag;
    if (infoPreContainer) infoPreContainer.scrollTop = 0;

    // Se già caricato in precedenza, usa subito la cache
    if (ytdlpInfoCache[flag]) return;

    isLoadingYtdlpInfo = true;
    try {
      const res = await invoke<string>('run_ytdlp_info', { flag });
      ytdlpInfoCache[flag] = res;
    } catch (err) {
      ytdlpInfoCache[flag] = `Errore durante l'esecuzione di ${flag}:\n${err}`;
    } finally {
      isLoadingYtdlpInfo = false;
    }
  }

  async function copyFilteredYtdlpInfo() {
    const textToCopy = filteredYtdlpLines.join('\n');
    if (!textToCopy) return;
    await navigator.clipboard.writeText(textToCopy);
    copiedInfoText = true;
    setTimeout(() => (copiedInfoText = false), 2000);
  }

  // Stati dedicati a Sezioni e Playlist
  let sectionRange = $state('00:00:00-00:00:00');
  let sectionUrl = $state('');
  let forceKeyframes = $state(false);

  let playlistItemsList = $state<PlaylistVideoItem[]>([]);
  let originalPlaylistCount = $state(0);
  let isLoadingPlaylist = $state(false);
  let lastLoadedPlaylistUrl = $state('');
  let playlistCurrent = $state(0);
  let playlistTotal = $state(0);
  let playlistCurrentTitle = $state('');
  let activePlaylistUrl = $state('');

  let rawUrls = $state('');
  let format = $state('mp4_compat');
  let quality = $state('best');

  // Cache anteprime miniature
  let previews = $state<Record<string, VideoPreview>>({});

  // Impostazioni (salvate in localStorage)
  let audioBitrate = $state('192K');
  let preferItalian = $state(true);
  let customDir = $state('');
  let defaultDir = $state('');

  // Sniffer
  let snifferUrl = $state('');
  let sniffedStreams = $state<SniffedStream[]>([]);

  // Cronologia
  let historyItems = $state<HistoryItem[]>([]);
  let copiedHistoryId = $state<string | null>(null);

  // Stato download
  let isReady = $state(false);
  let isDownloading = $state(false);
  let stopClicked = $state(false);
  let setupMessage = $state('Controllo componenti...');
  let filePercent = $state(0);
  let speedInfo = $state('');
  let queueCurrent = $state(0);
  let queueTotal = $state(0);

  let logs = $state<string[]>([]);
  let logContainer: HTMLDivElement | undefined = $state();
    function cleanSingleVideoUrl(rawUrl: string): string {
    const [urlPart, refererPart] = rawUrl.split('|');
    try {
      const parsed = new URL(urlPart.trim());
      const host = parsed.hostname.toLowerCase();

      if (host.includes('youtube.com') || host.includes('youtu.be')) {
        if (parsed.pathname === '/watch' && parsed.searchParams.has('v')) {
          const videoId = parsed.searchParams.get('v');
          const clean = `https://youtu.be/${videoId}`;

          return refererPart ? `${clean}|${refererPart}` : clean;
        }
        if (host.includes('youtu.be') && parsed.pathname.length > 1) {
          const videoId = parsed.pathname.slice(1);
          const clean = `https://youtu.be/${videoId}`;

          return refererPart ? `${clean}|${refererPart}` : clean;
        }
      }
    } catch {
      // Mantiene invariato se non è un URL standard / e il simbolo del dollaro $
    }
    return rawUrl;
  }

  let previousRawUrls = $state('');

  function convertAllToSingleUrls() {
    if (!rawUrls.trim()) return;
    const cleaned = rawUrls
      .split(/\r?\n/)
      .map((line) => (line.trim() ? cleanSingleVideoUrl(line.trim()) : ''))
      .filter((line) => line.length > 0)
      .join('\n');

    if (cleaned !== rawUrls.trim()) {
      previousRawUrls = rawUrls;
      rawUrls = cleaned;
    }
  }

  function restorePreviousUrls() {
    if (!previousRawUrls) return;
    rawUrls = previousRawUrls;
    previousRawUrls = '';
  }

  let parsedUrls = $derived(
    rawUrls
      .split(/\r?\n/)
      .map((u) => u.trim())
      .filter((u) => u.length > 0)
      .map((u) => (activeTab === 'download' ? cleanSingleVideoUrl(u) : u))
  );
  // Scarica automaticamente le miniature appena inserisci o incolli i link
  $effect(() => {
    const urls = parsedUrls;
    if (urls.length === 0) {
      previews = {};
      return;
    }
    if (!isReady) return;

    const timer = setTimeout(() => {
      for (const raw of urls) {
        if (!raw.startsWith('http://') && !raw.startsWith('https://')) continue;
        if (previews[raw]) continue;

        previews[raw] = { status: 'loading' };

        invoke<{
          title: string;
          thumbnail: string;
          extractor: string;
          uploader: string;
          duration: string;
          dynamic_range: string;
        }>('preview_metadata', { rawEntry: raw })
          .then((meta) => {
            previews[raw] = {
              status: 'loaded',
              title: meta.title,
              thumbnail: meta.thumbnail,
              extractor: meta.extractor,
              uploader: meta.uploader,
              duration: meta.duration,
              dynamicRange: meta.dynamic_range 
            };
          })
          .catch(() => {
            previews[raw] = { status: 'error' };
          });
      }
    }, 500);

    return () => clearTimeout(timer);
  });



  // Carica automaticamente l'elenco dei video nella tab Playlist
  $effect(() => {
    const firstUrl = parsedUrls[0]?.split('|')[0] || '';
    if (!firstUrl || !firstUrl.startsWith('http')) {
      playlistItemsList = [];
      originalPlaylistCount = 0;
      lastLoadedPlaylistUrl = '';
      return;
    }

    if (activeTab !== 'playlist' || !isReady || isDownloading) return;
    if (firstUrl === lastLoadedPlaylistUrl) return;

    const timer = setTimeout(() => {
      lastLoadedPlaylistUrl = firstUrl;
      loadPlaylistVideos();
    }, 600);

    return () => clearTimeout(timer);
  });



  function removeUrlFromQueue(target: string) {
    rawUrls = parsedUrls.filter((u) => u !== target).join('\n');
    const updatedPreviews = { ...previews };
    delete updatedPreviews[target];
    previews = updatedPreviews;
  }
  function getYoutubeEmbedUrl(rawUrl: string): string | null {
    try {
      const clean = rawUrl.split('|')[0].trim();
      const parsed = new URL(clean);
      const host = parsed.hostname.toLowerCase();

      if (host.includes('youtube.com') && parsed.searchParams.has('v')) {
        const videoId = parsed.searchParams.get('v');
        return `https://youtube.com/embed/${videoId}`;
      }
      if (host.includes('youtu.be') && parsed.pathname.length > 1) {
        const videoId = parsed.pathname.slice(1);
        return `https://youtube.com/embed/${videoId}`;
      }
    } catch {
      return null;
    }
    return null;
  }



  async function loadPlaylistVideos() {
    const firstUrl = parsedUrls[0]?.split('|')[0];
    if (!firstUrl) return;
    isLoadingPlaylist = true;
    playlistItemsList = [];
    originalPlaylistCount = 0;
    try {
      const items = await invoke<Omit<PlaylistVideoItem, 'selected'>[]>('fetch_playlist_items', {
        url: firstUrl
      });
      originalPlaylistCount = items.length;
      playlistItemsList = items.map((item) => ({ ...item, selected: true }));
    } catch (err) {
      await appendLog(`✗ Errore analisi playlist: ${err}`);
    } finally {
      isLoadingPlaylist = false;
    }
  }

function removePlaylistItem(index: number) {
  playlistItemsList = playlistItemsList.filter((i) => i.index !== index);
}



  async function handlePickFolder() {
    try {
      const selected = await invoke<string | null>('pick_folder');
      if (selected) {
        customDir = selected;
        saveSettings();
      }
    } catch (err) {
      await appendLog(`✗ Errore selezione cartella: ${err}`);
    }
  }

  function handleResetFolder() {
    customDir = '';
    saveSettings();
  }

  function saveHistory() {
    try {
      const cleanData = $state.snapshot(historyItems);
      localStorage.setItem('ytdlp_history', JSON.stringify(cleanData));
    } catch (err) {
      console.error('Errore salvataggio cronologia:', err);
    }
  }

  function saveSettings() {
    try {
      localStorage.setItem(
        'ytdlp_settings',
        JSON.stringify({
          format,
          quality,
          audioBitrate,
          preferItalian,
          customDir,
          embedSubs,
          autoCookies,
          rateLimit,
        })
      );
    } catch (err) {
      console.error('Errore salvataggio settaggi:', err);
    }
  }



  async function appendLog(line: string) {
    logs = [...logs.slice(-100), line];
    await tick();
    if (logContainer) {
      logContainer.scrollTop = logContainer.scrollHeight;
    }
  }

  async function handleOpenFolder() {
    try {
      await invoke('open_download_dir', { customDir });
    } catch (err) {
      await appendLog(`✗ Errore apertura cartella: ${err}`);
    }
  }

  async function handleOpenSniffer() {
    let target = snifferUrl.trim();
    if (!target) return;
    if (!target.startsWith('http://') && !target.startsWith('https://')) {
      target = 'https://' + target;
    }
    sniffedStreams = [];
    try {
      await invoke('open_sniffer', { targetUrl: target });
    } catch (err) {
      await appendLog(`✗ ${err}`);
    }
  }

  function addSniffedToQueue(stream: SniffedStream) {
    const entry = stream.referer ? `${stream.url}|${stream.referer}` : stream.url;
    rawUrls = rawUrls.trim() ? `${rawUrls.trim()}\n${entry}` : entry;
  }

  async function clearHistory() {
    historyItems = [];
    try {
      await invoke('clear_history_cmd');
    } catch (err) {
      console.error('Errore cancellazione cronologia:', err);
    }
  }

  async function removeHistoryItem(id: string) {
    historyItems = historyItems.filter((item) => item.id !== id);
    saveHistory();
    try {
      await invoke('remove_history_item_cmd', { id });
    } catch (err) {
      console.error('Errore rimozione elemento cronologia:', err);
    }
  }

  function redownloadFromHistory(url: string) {
    if (!parsedUrls.includes(url.trim())) {
      rawUrls = rawUrls.trim() ? `${rawUrls.trim()}\n${url.trim()}` : url.trim();
    }
    activeTab = 'download';
  }

  async function copyHistoryUrl(id: string, url: string) {
    try {
      await navigator.clipboard.writeText(url);
      copiedHistoryId = id;
      setTimeout(() => {
        if (copiedHistoryId === id) copiedHistoryId = null;
      }, 2000);
    } catch (err) {
      console.error('Errore copia negli appunti:', err);
    }
  }

  async function openHistoryUrl(url: string) {
    try {
      await invoke('open_external_url', { url });
    } catch (err) {
      await appendLog(`✗ Errore apertura link: ${err}`);
    }
  }
  onMount(() => {
    // Caricamento Settaggi isolato
    try {
      const savedSet = localStorage.getItem('ytdlp_settings');
      if (savedSet) {
        const parsed = JSON.parse(savedSet);
        if (parsed.format) format = parsed.format;
        if (parsed.quality) quality = parsed.quality;
        if (parsed.audioBitrate) audioBitrate = parsed.audioBitrate;
        if (typeof parsed.preferItalian === 'boolean') preferItalian = parsed.preferItalian;
        if (typeof parsed.customDir === 'string') customDir = parsed.customDir;
		if (parsed.embedSubs !== undefined) embedSubs = parsed.embedSubs;
        if (parsed.autoCookies !== undefined) autoCookies = parsed.autoCookies;
		if (parsed.rateLimit) rateLimit = parsed.rateLimit;
      }
    } catch (err) {
      console.error('Errore lettura settaggi:', err);
    }

    let unlistenSetup: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;
    let unlistenSniffer: (() => void) | undefined;
    let unlistenCompleted: (() => void) | undefined;

    (async () => {
      try {
        defaultDir = await invoke<string>('get_default_download_dir');
      } catch {}

      try {
        historyItems = await invoke<HistoryItem[]>('load_history');
      } catch (err) {
        console.error('Errore lettura cronologia:', err);
      }

      try {
        unlistenSetup = await listen<string>('setup-status', (event) => {
          setupMessage = event.payload;
        });

        unlistenSniffer = await listen<SniffedStream>('stream-sniffed', (event) => {
          const item = event.payload;
          if (!sniffedStreams.some((s) => s.url === item.url)) {
            sniffedStreams = [item, ...sniffedStreams];
          }
        });

        unlistenCompleted = await listen<HistoryItem>('download-completed-item', (event) => {
          historyItems = [event.payload, ...historyItems];
          saveHistory();
        });

        unlistenProgress = await listen<string>('download-progress', (event) => {
          const line = event.payload.trim();
          if (!line) return;

          if (line.startsWith('[QUEUE]|')) {
            const parts = line.split('|');
            queueCurrent = parseInt(parts[1] || '0', 10);
            queueTotal = parseInt(parts[2] || '0', 10);
            playlistCurrent = 0;
            playlistTotal = 0;
            filePercent = 0;
            speedInfo = '';
            appendLog(`=== Link ${queueCurrent} di ${queueTotal}: ${parts[3]} ===`);
            return;
          }

          if (line.includes('[PROGRESS]|')) {
            const idx = line.indexOf('[PROGRESS]|');
            const parts = line.slice(idx).split('|');
            const pctStr = parts[1]?.replace('%', '').trim();
            const speed = parts[2]?.trim() || '';
            const eta = parts[3]?.trim() || '';

            const parsed = parseFloat(pctStr);
            if (!isNaN(parsed) && parsed >= 0 && parsed <= 100) {
              filePercent = parsed;
            }
            if (speed && speed !== 'NA') {
              speedInfo = `${speed} • ETA: ${eta}`;
            }
            return;
          }

          if (line.includes('[PLAYLIST_ITEM]|||')) {
            const idx = line.indexOf('[PLAYLIST_ITEM]|||');
            const parts = line.slice(idx).split('|||');
            const itemIndex = parseInt(parts[1] || '0', 10);
            const itemTotal = parseInt(parts[2] || '0', 10);
            const itemTitle = parts[3]?.trim() || '';
            const itemThumb = parts[4]?.trim() || '';
            const itemDuration = parts[5]?.trim() || '';
            const itemUploader = parts[6]?.trim() || '';

            if (!isNaN(itemIndex) && itemIndex > 0) playlistCurrent = itemIndex;
            if (!isNaN(itemTotal) && itemTotal > 0) playlistTotal = itemTotal;

            if (itemTitle && itemTitle !== 'NA') {
              playlistCurrentTitle = itemTitle;

              if (activePlaylistUrl) {
                const prev = previews[activePlaylistUrl];
                const validThumb =
                  itemThumb && itemThumb.startsWith('http') ? itemThumb : prev?.thumbnail;

                previews[activePlaylistUrl] = {
                  status: 'loaded',
                  title: itemTitle,
                  thumbnail: validThumb,
                  extractor: prev?.extractor || 'Playlist',
                  uploader: itemUploader && itemUploader !== 'NA' ? itemUploader : prev?.uploader,
                  duration: itemDuration && itemDuration !== 'NA' ? itemDuration : prev?.duration
                };
              }
            }

            filePercent = 0;
            speedInfo = '';
            appendLog(`▶ Video ${playlistCurrent}/${playlistTotal || '?'}: ${itemTitle}`);
            return;
          }

          if (line.startsWith('frame=') && line.includes('time=')) {
            const timeMatch = line.match(/time=(\d{2}:\d{2}:\d{2})/);
            const speedMatch = line.match(/speed=\s*([^\s]+)/);
            if (timeMatch) {
              speedInfo = `Taglio FFmpeg: ${timeMatch[1]}${speedMatch ? ` • ${speedMatch[1]}` : ''}`;
            }
          }

          const itemMatch = line.match(/Downloading item (\d+) of (\d+)/i);
          if (itemMatch) {
            playlistCurrent = parseInt(itemMatch[1], 10);
            playlistTotal = parseInt(itemMatch[2], 10);
            filePercent = 0;
            speedInfo = '';
          }

          const fallbackPct = line.match(/(\d+(?:\.\d+)?)%/);
          if (fallbackPct) {
            const val = parseFloat(fallbackPct[1]);
            if (!isNaN(val) && val >= 0 && val <= 100) {
              filePercent = val;
            }
          }

          appendLog(line);
        });
      } catch (err) {
        console.error('Errore registrazione listener Tauri:', err);
      }

      try {
        await invoke('ensure_dependencies');
        isReady = true;
        invoke('auto_update_tools').catch(console.error);
      } catch (err) {
        setupMessage = `Errore configurazione: ${err}`;
      }
    })();

    return () => {
      if (unlistenSetup) unlistenSetup();
      if (unlistenProgress) unlistenProgress();
      if (unlistenSniffer) unlistenSniffer();
      if (unlistenCompleted) unlistenCompleted();
    };
  });

  async function handleDownload() {
    if (parsedUrls.length === 0 || !isReady || isDownloading) return;
    isDownloading = true;
    stopClicked = false;
    filePercent = 0;
    queueCurrent = 0;
    queueTotal = parsedUrls.length;
    playlistCurrent = 0;
    playlistTotal = 0;
    speedInfo = '';

    const isPlaylistMode = activeTab === 'playlist';
    logs = [
      isPlaylistMode
        ? `Avvio download playlist (${parsedUrls.length} link)...`
        : `Avvio coda di ${parsedUrls.length} link...`
    ];

    try {
      if (isPlaylistMode) {
        const selectedItems = playlistItemsList.filter((i) => i.selected);

        if (originalPlaylistCount > 0 && selectedItems.length === 0) {
          await appendLog('✗ Nessun video selezionato nella playlist.');
          return;
        }

        const isFullOriginalPlaylist =
          originalPlaylistCount === 0 ||
          (playlistItemsList.length === originalPlaylistCount &&
            selectedItems.length === originalPlaylistCount);

        const selectedIndices = isFullOriginalPlaylist
          ? ''
          : selectedItems.map((i) => i.index).join(',');

        for (const plUrl of parsedUrls) {
          if (stopClicked) break;
          activePlaylistUrl = plUrl;
          playlistCurrentTitle = '';
          const res = await invoke<string>('start_playlist_download', {
            url: plUrl.split('|')[0],
            format,
            quality,
            audioBitrate,
            preferItalian,
            customDir,
            playlistItems: plUrl === parsedUrls[0] ? selectedIndices : '',
            embedSubs,
            autoCookies,
			rate_limit
          });
          await appendLog(`✓ ${res}`);
        }
      } else {
        const res = await invoke<string>('start_download', {
          urls: parsedUrls,
          format,
          quality,
          audioBitrate,
          preferItalian,
          customDir,
          embedSubs,
          autoCookies,
		  rateLimit
        });
        await appendLog(`✓ ${res}`);
      }

      if (!stopClicked) {
        filePercent = 100;
        queueCurrent = queueTotal;
      }
    } catch (err) {
      await appendLog(`✗ ${err}`);
    } finally {
      isDownloading = false;
      stopClicked = false;
      activePlaylistUrl = '';
    }
  }



  async function handleSectionDownload() {
    const cleanRange = sectionRange.trim();
    if (
      !sectionUrl.trim() ||
      !cleanRange ||
      cleanRange === '00:00:00-00:00:00' ||
      !isReady ||
      isDownloading
    )
      return;

    isDownloading = true;
    stopClicked = false;
    filePercent = 0;
    speedInfo = '';
    logs = [`Avvio download sezione (${cleanRange})...`];

    try {
      const res = await invoke<string>('start_section_download', {
        url: sectionUrl.trim(),
        sectionRange: cleanRange,
        forceKeyframes,
        format,
        quality,
        audioBitrate,
        preferItalian,
        customDir
      });
      await appendLog(`✓ ${res}`);
      if (!stopClicked) filePercent = 100;
    } catch (err) {
      await appendLog(`✗ ${err}`);
    } finally {
      isDownloading = false;
      stopClicked = false;
    }
  }

  async function handleStop() {
    if (!isDownloading) return;
    stopClicked = true;
    await appendLog('Interruzione in corso...');
    try {
      await invoke('stop_download');
    } catch (err) {
      await appendLog(`✗ Errore stop: ${err}`);
    }
  }
</script>


<main class="container">
  <div class="top-header">
    <h1>yt-dlp GUI <span class="author">v{pkg.version} • by {pkg.author}</span></h1>
    <div class="status-pill" class:ready={isReady}>{setupMessage}</div>
  </div>

  <!-- Barra di navigazione a schede -->
  <nav class="tabs-nav">
    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'download'}
      onclick={() => (activeTab = 'download')}
    >
      Download
      {#if isDownloading}
        <span class="tab-badge">{queueTotal > 0 ? queueTotal : 1}</span>
      {/if}
    </button>
    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'playlist'}
      onclick={() => (activeTab = 'playlist')}
    >
      Playlist
    </button>
<button
  type="button"
  class="tab-btn"
  class:active={activeTab === 'sections'}
  onclick={() => (activeTab = 'sections')}
>
  Sezioni
</button>
    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'queue'}
      onclick={() => (activeTab = 'queue')}
    >
      Coda
      {#if parsedUrls.length > 0}
        <span class="tab-badge">{parsedUrls.length}</span>
      {/if}
    </button>

    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'history'}
      onclick={() => (activeTab = 'history')}
    >
      Cronologia
      {#if historyItems.length > 0}
        <span class="tab-badge">{historyItems.length}</span>
      {/if}
    </button>

    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'settings'}
      onclick={() => (activeTab = 'settings')}
    >
      Settaggi
    </button>

    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'about'}
      onclick={() => (activeTab = 'about')}
    >
      Info
    </button>
	    <button
      type="button"
      class="tab-btn"
      class:active={activeTab === 'source'}
      onclick={() => (activeTab = 'source')}
    >
      Sorgente
    </button>
  <button
    type="button"
    class="tab-btn"
    class:active={activeTab === 'ytdlp_docs'}
    onclick={() => (activeTab = 'ytdlp_docs')}
  >
    Comandi
  </button>
  </nav>
  <!-- TAB 1 & 2: DOWNLOAD / PLAYLIST -->
  {#if activeTab === 'download' || activeTab === 'playlist'}
    {#if activeTab === 'download'}
      <div class="sniffer-bar">
        <input
          type="text"
          bind:value={snifferUrl}
          placeholder="URL pagina web da analizzare con Sniffer in background..."
          onkeydown={(e) => e.key === 'Enter' && handleOpenSniffer()}
        />
        <button type="button" class="btn-sniffer" onclick={handleOpenSniffer}>
          Sniff
        </button>
      </div>

      {#if sniffedStreams.length > 0}
        <div class="sniffed-panel">
          <div class="sniffed-header">
            <span>Flussi rilevati ({sniffedStreams.length}) — clicca per aggiungere:</span>
            <button type="button" class="btn-clear-small" onclick={() => (sniffedStreams = [])}>
              Pulisci
            </button>
          </div>
          <div class="sniffed-list">
            {#each sniffedStreams as stream}
              <button type="button" class="sniffed-item" onclick={() => addSniffedToQueue(stream)}>
                <span class="badge-type">{stream.stream_type}</span>
                <span class="stream-url">{stream.url}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}
    {/if}

    <div class="textarea-wrapper">
      <textarea
        bind:value={rawUrls}
        rows="4"
        oninput={() => (previousRawUrls = '')}
        placeholder={activeTab === 'playlist'
          ? 'Incolla uno o più link di Playlist (salva in una cartella dedicata numerata)...'
          : 'Incolla uno o più link (uno per riga)...'}
        disabled={!isReady || isDownloading}
      ></textarea>
      <div
        style="display: flex; justify-content: space-between; align-items: center; margin-top: 0.4rem; min-height: 24px;"
      >
        <span style="font-size: 0.75rem; color: #8d8d8d;">
          {parsedUrls.length === 1 ? '1 link pronto' : `${parsedUrls.length} link pronti`}
        </span>

        {#if activeTab === 'download'}
          <div style="display: flex; gap: 0.4rem; align-items: center;">
            {#if previousRawUrls}
              <button
                type="button"
                class="btn-requeue"
                disabled={isDownloading}
                onclick={restorePreviousUrls}
              >
                ↩ Ripristina
              </button>
            {/if}

            {#if parsedUrls.length > 0}
              <button
                type="button"
                class="btn-requeue"
                disabled={isDownloading}
                onclick={convertAllToSingleUrls}
              >
                ✂ Tronca / Pulisci link
              </button>
            {/if}
          </div>
        {/if}
      </div>
    </div>



    {#if activeTab === 'playlist'}
      <div style="margin-top: 0.6rem; margin-bottom: 0.4rem; display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center;">
        <button
          type="button"
          class="btn-clean-action"
          onclick={() => {
            lastLoadedPlaylistUrl = parsedUrls[0]?.split('|')[0] || '';
            loadPlaylistVideos();
          }}
          disabled={!isReady || parsedUrls.length === 0 || isLoadingPlaylist || isDownloading}
        >
          {isLoadingPlaylist ? 'Caricamento elenco...' : 'Ricarica video playlist'}
        </button>

        {#if playlistItemsList.length > 0}
          <button
            type="button"
            class="btn-clear-small"
            onclick={() => {
              const allSelected = playlistItemsList.every((i) => i.selected);
              playlistItemsList = playlistItemsList.map((i) => ({ ...i, selected: !allSelected }));
            }}
          >
            Seleziona / Deseleziona tutti ({playlistItemsList.filter((i) => i.selected).length}/{playlistItemsList.length})
          </button>
        {/if}
      </div>

      {#if playlistItemsList.length > 0}

    <div
      class="cards-list"
	  style="max-height: 260px; overflow-y: auto; overflow-x: hidden; margin-top: 0.8rem; margin-bottom: 0.4rem; width: 100%; box-sizing: border-box;"
    >
      {#each playlistItemsList as item (item.index)}
        <div
          class="history-card"
          style="opacity: {item.selected ? 1 : 0.45}; display: flex; align-items: center; gap: 0.6rem; width: 100%; max-width: 100%; height: auto; min-height: 54px; padding: 0.45rem 0.6rem; box-sizing: border-box;"
        >
          <input
            type="checkbox"
            bind:checked={item.selected}
            disabled={isDownloading}
            style="flex-shrink: 0;"
          />

          {#if item.thumbnail}
            <img
              src={item.thumbnail}
              alt=""
              class="thumb"
              style="width: 76px; height: 44px; object-fit: cover; flex-shrink: 0; border-radius: 3px;"
            />
          {:else}
            <div
              class="thumb-placeholder"
              style="width: 76px; height: 44px; flex-shrink: 0;"
            >
              MEDIA
            </div>
          {/if}

          <div
            class="history-info"
            style="flex: 1; min-width: 0; overflow: hidden;"
          >
            <div
              class="history-title"
              title={item.title}
              style="white-space: nowrap; overflow: hidden; text-overflow: ellipsis; line-height: 1.3;"
            >
              #{item.index} - {item.title}
            </div>
            <div
              class="history-meta"
              style="font-size: 0.72rem; color: #8d8d8d; margin-top: 0.15rem; line-height: 1.2;"
            >
              <span>Durata: {item.duration}</span>
            </div>
          </div>

          <button
            type="button"
            class="btn-link-action"
            title="Rimuovi dalla lista"
            disabled={isDownloading}
            style="flex-shrink: 0;"
            onclick={() => removePlaylistItem(item.index)}
          >
            ✕
          </button>
        </div>
      {/each}

    </div>
  {/if}
{/if}
    <!-- ANTEPRIMA MINIATURE APPENA INSERISCI I LINK -->
    {#if parsedUrls.length === 1 && activeTab !== 'playlist' && getYoutubeEmbedUrl(parsedUrls[0])}
      <div
        style="position: relative; width: 100%; {showLogs ? 'height: 100%;' : 'aspect-ratio: 16 / 9; max-height: 360px;'} border-radius: 8px; overflow: hidden; margin: 0.6rem 0; background: #000; transition: height 0.2s ease;"
      >
        <iframe
          src={getYoutubeEmbedUrl(parsedUrls[0])}
          title="Anteprima video"
          style="width: 100%; height: 100%; border: none;"
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
          allowfullscreen
        ></iframe>
        {#if !isDownloading}
          <button
            type="button"
            class="btn-link-action"
            title="Rimuovi link"
            style="position: absolute; top: 8px; right: 8px; z-index: 10; background: rgba(0,0,0,0.75); border-radius: 4px; padding: 4px 8px;"
            onclick={() => removeUrlFromQueue(parsedUrls[0])}
          >
            ✕
          </button>
        {/if}
      </div>
    {:else if parsedUrls.length > 0 && activeTab !== 'playlist'}
      <div
        class="preview-strip"
        style="max-height: {showLogs ? '120px' : '320px'}; overflow-y: auto; transition: max-height 0.2s ease;"
      >
        {#each parsedUrls as url, i (url + '_' + i)}
          {@const info = previews[url]}
          <div class="history-card">
            {#if info?.status === 'loaded' && info.thumbnail}
              <img src={info.thumbnail} alt="" class="thumb" />
            {:else if info?.status === 'loading'}
              <div class="thumb-placeholder">...</div>
            {:else}
              <div class="thumb-placeholder">MEDIA</div>
            {/if}

            <div class="history-info">
              <div class="history-title" title={info?.title || url}>
                {info?.status === 'loaded' && info.title ? info.title : url}
              </div>
              <div class="history-meta">
                {#if info?.status === 'loaded'}
                  <span class="platform-badge">{info.extractor}</span>
                  <span>• {info.uploader}</span>
                  <span>• {info.duration}</span>
                  {#if info.filesize}
                    <span>• ~{info.filesize}</span>
                  {/if}
                  {#if info.dynamicRange && info.dynamicRange !== 'SDR' && info.dynamicRange !== 'NA'}
                    <span class="hdr-badge">{info.dynamicRange}</span>
                  {/if}
                {:else if info?.status === 'loading'}
                  <span>Recupero anteprima in corso...</span>
                {:else}
                  <span>Link pronto per il download</span>
                {/if}
              </div>
            </div>

            {#if !isDownloading}
              <button
                type="button"
                class="btn-link-action"
                title="Rimuovi link"
                onclick={() => removeUrlFromQueue(url)}
              >
                ✕
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}




    <div class="controls-row">
      <select bind:value={format} disabled={!isReady || isDownloading}>
        <optgroup label="Video Compatibile (H.264 / AAC)">
          <option value="mp4_compat">MP4 Compatibile</option>
          <option value="mp4_compat_plus_mp3">MP4 Compatibile + MP3 a parte</option>
        </optgroup>
        <optgroup label="Video Massima Qualità">
          <option value="mp4">MP4 Alta Qualità</option>
          <option value="mp4_plus_mp3">MP4 Alta Qualità + MP3 a parte</option>
          <option value="mkv">MKV (Massima qualità / 4K)</option>
          <option value="mkv_plus_mp3">MKV + MP3 a parte</option>
        </optgroup>
        <optgroup label="Solo Audio">
          <option value="mp3">Audio MP3 ({audioBitrate})</option>
          <option value="m4a">Audio M4A (AAC originale)</option>
          <option value="opus">Audio Opus (Nativo)</option>
          <option value="flac">Audio FLAC (Lossless)</option>
        </optgroup>
      </select>

      {#if format.startsWith('mp4') || format.startsWith('mkv')}
        <select bind:value={quality} disabled={!isReady || isDownloading}>
          <option value="best">Migliore</option>
          <option value="4320">8K (4320p)</option>
          <option value="2160">4K (2160p)</option>
          <option value="1440">2K (1440p)</option>
          <option value="1080">1080p</option>
          <option value="720">720p</option>
          <option value="480">480p</option>
          <option value="360">360p</option>
          <option value="240">240p</option>
          <option value="144">144p</option>
        </select>
      {/if}

      <div class="action-buttons">
        <button type="button" class="btn-folder" onclick={handleOpenFolder}>
          Cartella
        </button>

        {#if !isDownloading}
          <button
            class="btn-start"
            onclick={handleDownload}
            disabled={!isReady || parsedUrls.length === 0}
          >
            {activeTab === 'playlist'
              ? 'Scarica Playlist'
              : `Scarica ${parsedUrls.length > 1 ? `(${parsedUrls.length})` : ''}`}
          </button>
        {:else}
          <button class="btn-stop" onclick={handleStop}>
            Stop
          </button>
        {/if}
      </div>
    </div>

    {#if isDownloading || logs.length > 0}
      <div class="progress-box">
        {#if queueTotal > 1}
          <div class="bar-section">
            <div class="bar-header">
              <span>Coda Multilink</span>
              <strong>Link {queueCurrent} di {queueTotal}</strong>
            </div>
            <progress class="queue-progress" value={queueCurrent} max={queueTotal}></progress>
          </div>
        {/if}

        {#if playlistTotal > 0}
          <div class="bar-section">
            <div class="bar-header">
              <span>
                {playlistCurrentTitle
                  ? `In download: ${playlistCurrentTitle}`
                  : 'Avanzamento Playlist'}
              </span>
              <strong>Video {playlistCurrent} di {playlistTotal}</strong>
            </div>
            <progress class="queue-progress" value={playlistCurrent} max={playlistTotal}></progress>
          </div>
        {/if}


        <div class="bar-section">
          <div class="bar-header">
            <span>File corrente: <strong>{filePercent.toFixed(1)}%</strong></span>
            <span class="speed">{speedInfo}</span>
          </div>
          <progress value={filePercent} max="100"></progress>
        </div>

        <div style="display: flex; justify-content: space-between; align-items: center; margin: 0.6rem 0 0.4rem;">
          <label class="toggle-setting" style="margin-top: 0;">
            <input type="checkbox" bind:checked={showLogs} onchange={saveSettings} />
            <span class="toggle-slider"></span>
            <span>Mostra log terminale</span>
          </label>

          {#if showLogs && logs.length > 0}
            <button type="button" class="btn-clear-small" onclick={() => (logs = [])}>
              Pulisci
            </button>
          {/if}
        </div>

        {#if showLogs}
          <div class="log-terminal" bind:this={logContainer}>
            {#each logs as line}
              <div class="log-line">{line}</div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  {/if}

  <!-- TAB QUEUE: CODA CON MINIATURE -->
  {#if activeTab === 'queue'}
    <div class="section-header">
      <span>{parsedUrls.length} {parsedUrls.length === 1 ? 'link in coda' : 'link in coda'}</span>
      {#if parsedUrls.length > 0 && !isDownloading}
        <button type="button" class="btn-link-action" onclick={() => (rawUrls = '')}>
          Svuota coda
        </button>
      {/if}
    </div>

    {#if parsedUrls.length === 0}
      <div class="empty-state">Nessun link nella coda attuale.</div>
    {:else}
      <div class="cards-list">
        {#each parsedUrls as url, i (url + '_' + i)}
          {@const isActive = isDownloading && queueCurrent === i + 1}
          {@const info = previews[url]}
          <div class="history-card" class:active-item={isActive}>
            <span class="queue-num">#{i + 1}</span>

            {#if info?.status === 'loaded' && info.thumbnail}
              <img src={info.thumbnail} alt="" class="thumb" />
            {:else}
              <div class="thumb-placeholder">MEDIA</div>
            {/if}

            <div class="history-info">
              <div class="history-title" title={info?.title || url}>
                {info?.status === 'loaded' && info.title ? info.title : url}
              </div>
              <div class="history-meta">
                {#if info?.status === 'loaded'}
                  <span class="platform-badge">{info.extractor}</span>
                  <span>• {info.uploader}</span>
                  <span>• {info.duration}</span>
                {:else}
                  <span>{url}</span>
                {/if}
              </div>
            </div>

            {#if isActive}
              <span class="badge-live">IN CORSO</span>
            {:else if !isDownloading}
              <button
                type="button"
                class="btn-link-action"
                title="Rimuovi dalla coda"
                onclick={() => removeUrlFromQueue(url)}
              >
                ✕
              </button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}

  <!-- TAB 3: HISTORY -->
  {#if activeTab === 'history'}
    <div class="section-header">
      <span>{historyItems.length} {historyItems.length === 1 ? 'elemento' : 'elementi'}</span>
      {#if historyItems.length > 0}
        <button type="button" class="btn-link-action" onclick={clearHistory}>
          Cancella tutto
        </button>
      {/if}
    </div>

    {#if historyItems.length === 0}
      <div class="empty-state">Nessun download completato nella cronologia.</div>
    {:else}
      <div class="cards-list">
        {#each historyItems as item (item.id)}
          <div class="history-card">
          {#if item.thumbnail}
            <img
              src={item.thumbnail}
              alt=""
              class="thumb"
              style="flex-shrink: 0;"
            />
          {/if}


            <div class="history-info">
              <div class="history-title" title={item.title}>{item.title}</div>
              <div class="history-meta">
                <span class="platform-badge">{item.extractor}</span>
                <span>• {item.uploader}</span>
                <span>• {item.duration}</span>
                <span>• {item.timestamp}</span>
              </div>
            </div>

            <div class="history-actions">
			              <button
                type="button"
                class="btn-requeue"
                title="Apri link nel browser"
                onclick={() => openHistoryUrl(item.url)}
              >
                Apri ↗
              </button>
			              <button
                type="button"
                class="btn-requeue"
                title="Copia URL negli appunti"
                onclick={() => copyHistoryUrl(item.id, item.url)}
              >
                {copiedHistoryId === item.id ? '✓ Copiato' : 'Copia'}
              </button>
              <button
                type="button"
                class="btn-requeue"
                title="Aggiungi di nuovo alla coda"
                onclick={() => redownloadFromHistory(item.url)}
              >
                + Coda
              </button>

              <button
                type="button"
                class="btn-link-action"
                title="Rimuovi dalla cronologia"
                onclick={() => removeHistoryItem(item.id)}
              >
                ✕
              </button>
            </div>
          </div>
        {/each}

      </div>
    {/if}
  {/if}
  {#if activeTab === 'sections'}
  <div class="settings-panel">
    <div class="setting-row">
      <label for="sec-url">Link del Video:</label>
      <input
        id="sec-url"
        type="text"
        bind:value={sectionUrl}
        placeholder="Incolla il link del video (es. https://youtube.com...)..."
        disabled={!isReady || isDownloading}
      />
    </div>

    <div class="setting-row">
      <label for="sec-range">Intervallo tempo o Capitolo (<code>--download-sections</code>):</label>
      <input
        id="sec-range"
        type="text"
        bind:value={sectionRange}
        placeholder="Es. 00:01:30-00:03:15  oppure  00:10:00-inf  oppure  Intro"
        disabled={!isReady || isDownloading}
      />
      <small style="color: #8d8d8d; font-size: 1.0rem; margin-top: 0.25rem; display: block;">
        Formati supportati: <code>MM:SS-MM:SS</code>, <code>HH:MM:SS-HH:MM:SS</code>, <code>00:05:00-inf</code> (fino alla fine) o il nome esatto di un capitolo.
      </small>
    </div>

      <label class="toggle-setting">
        <input type="checkbox" bind:checked={forceKeyframes} />
        <span class="toggle-slider"></span>
        <span>Taglio preciso al fotogramma (ricodifica con --force-keyframes-at-cuts)</span>
      </label>

    <div class="actions" style="margin-top: 0.8rem; display: flex; gap: 0.5rem;">
      {#if !isDownloading}
        <button
          type="button"
          class="btn-clean-action"
          onclick={handleSectionDownload}
          disabled={!isReady || !sectionUrl.trim() || !sectionRange.trim() || sectionRange.trim() === '00:00:00-00:00:00'}
        >
          Scarica Sezione
        </button>
      {:else}
        <button type="button" class="stop-btn" onclick={handleStop} disabled={stopClicked}>
          {stopClicked ? 'Interruzione in corso...' : 'Interrompi'}
        </button>
      {/if}

      <button type="button" class="btn-clean-action" onclick={handleOpenFolder}>
        Apri Cartella
      </button>

    </div>
  </div>
{/if}

  <!-- TAB 4: SETTINGS -->
  {#if activeTab === 'settings'}
    <div class="settings-panel">
      <div class="setting-row">
        <label for="dir-input">Cartella di destinazione (lascia vuoto per Download predefinita):</label>
        <div class="dir-picker-group">
          <input
            id="dir-input"
            type="text"
            bind:value={customDir}
            placeholder={defaultDir || 'Cartella Download predefinita'}
            onchange={saveSettings}
          />
          <button type="button" class="btn-folder" onclick={handlePickFolder}>
            Sfoglia...
          </button>
          {#if customDir}
            <button type="button" class="btn-clear-small" onclick={handleResetFolder}>
              Reset
            </button>
          {/if}
        </div>
      </div>

      <div class="setting-row">
        <label for="format-select">Formato Output:</label>
        <select id="format-select" bind:value={format} onchange={saveSettings}>
          <option value="mp4">MP4 (Standard)</option>
          <option value="mp4_compat">MP4 (Alta compatibilità H.264)</option>
          <option value="mkv">MKV (Massima qualità / 4K)</option>
          <option value="mp4_plus_mp3">MP4 + MP3</option>
          <option value="mkv_plus_mp3">MKV + MP3</option>
          <option value="mp3">Solo Audio (MP3)</option>
          <option value="m4a">Solo Audio (M4A)</option>
          <option value="flac">Solo Audio (FLAC)</option>
          <option value="opus">Solo Audio (Opus)</option>
        </select>
      </div>

      <div class="setting-row">
        <label for="quality-select">Risoluzione Video:</label>
        <select id="quality-select" bind:value={quality} onchange={saveSettings}>
          <option value="best">Massima disponibile</option>
          <option value="4320">8K (4320p)</option>
          <option value="2160">4K (2160p)</option>
          <option value="1440">2K (1440p)</option>
          <option value="1080">1080p (Full HD)</option>
          <option value="720">720p (HD)</option>
          <option value="480">480p (SD)</option>
          <option value="360">360p</option>
          <option value="240">240p</option>
          <option value="144">144p</option>
        </select>
      </div>

      <div class="setting-row">
        <label for="bitrate-select">Qualità Audio MP3:</label>
        <select id="bitrate-select" bind:value={audioBitrate} onchange={saveSettings}>
          <option value="128K">128 kbps</option>
          <option value="192K">192 kbps (Consigliato)</option>
          <option value="320K">320 kbps (Massima)</option>
        </select>
      </div>

      <div class="setting-row">
        <label for="rate-limit-select">Limite Velocità Download:</label>
        <select id="rate-limit-select" bind:value={rateLimit} onchange={saveSettings}>
          <option value="unlimited">Illimitata (Massima velocità)</option>
          <option value="20M">20 MB/s</option>
          <option value="10M">10 MB/s</option>
          <option value="5M">5 MB/s</option>
          <option value="2M">2 MB/s</option>
          <option value="1M">1 MB/s</option>
          <option value="500K">500 KB/s</option>
        </select>
      </div>


      <label class="toggle-setting">
        <input type="checkbox" bind:checked={preferItalian} onchange={saveSettings} />
        <span class="toggle-slider"></span>
        <span>Preferisci traccia audio in Italiano (se disponibile, altrimenti originale)</span>
      </label>

      <label class="toggle-setting">
        <input type="checkbox" bind:checked={embedSubs} onchange={saveSettings} />
        <span class="toggle-slider"></span>
        <span>Incorpora sottotitoli nel video (IT / EN)</span>
      </label>

      <label class="toggle-setting">
        <input type="checkbox" bind:checked={autoCookies} onchange={saveSettings} />
        <span class="toggle-slider"></span>
        <span>Usa automaticamente cookie del browser</span>
      </label>

      <div class="setting-actions">
        <button
          type="button"
          class="btn-folder"
          onclick={() => invoke('auto_update_tools')}
        >
          Verifica aggiornamenti yt-dlp & Deno ora
        </button>
      </div>
    </div>
  {/if}

  {#if activeTab === 'source'}
    <div class="settings-panel">
      <div style="display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; margin-bottom: 0.7rem; flex-wrap: wrap;">
        <div style="display: flex; align-items: center; gap: 0.5rem;">
          <label for="source-select" style="margin: 0;">File:</label>
          <select id="source-select" bind:value={selectedSourceFile}>
            <option value="rust">src-tauri/src/lib.rs (Backend Rust)</option>
            <option value="svelte">src/routes/+page.svelte (Frontend Svelte)</option>
            <option value="cargo">src-tauri/Cargo.toml (Dipendenze Rust)</option>
            <option value="tauri">src-tauri/tauri.conf.json (Configurazione Tauri)</option>
          </select>
        </div>

        <button type="button" class="btn-requeue" onclick={copySourceCode}>
          {copiedSource ? '✓ Copiato!' : 'Copia tutto il codice'}
        </button>
      </div>

      <pre
        style="margin: 0; padding: 0.85rem; background-color: #111111; border: 1px solid #393939; border-radius: 4px; max-height: 430px; overflow: auto; font-size: 0.76rem; line-height: 1.45; tab-size: 4;"
      ><code class="hljs">{@html highlightedCode}</code></pre>
    </div>
  {/if}

  <!-- TAB 5: ABOUT -->
  {#if activeTab === 'about'}
    <div class="about-panel">
      <h2>yt-dlp GUI <span class="author">by AL</span></h2>
      <p>Interfaccia desktop leggera, veloce e moderna basata su Rust, Tauri v2 e Svelte 5.</p>

      <!-- Barra scorrevole continua (si ferma al passaggio del mouse) -->
      <div class="tech-marquee">
        <div class="tech-track">
          <button
            type="button"
            class="tech-chip github-chip"
            onclick={() => openHistoryUrl('https://github.com/leonia976')}
          >
            <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/>
            </svg>
            <span>GitHub Repo ↗</span>
          </button>

          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://rust-lang.org')}>🦀 Rust Backend ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://v2.tauri.app')}>⚡ Tauri v2 ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://svelte.dev')}>🔥 Svelte 5 Runes ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://typescriptlang.org')}>📘 TypeScript ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/yt-dlp/yt-dlp')}>🎬 yt-dlp Engine ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://www.gyan.dev/ffmpeg/builds/')}>🎞️ FFmpeg & FFprobe ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/denoland/deno/')}>🦕 Deno JS Runtime ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/wez/atomicparsley')}>🏷️ AtomicParsley ↗</button>

          <!-- Duplicato per scorrimento infinito senza stacchi -->
          <button
            type="button"
            class="tech-chip github-chip"
            onclick={() => openHistoryUrl('https://github.com/leonia976')}
          >
            <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/>
            </svg>
            <span>GitHub Repo ↗</span>
          </button>

          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://rust-lang.org')}>🦀 Rust Backend ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://v2.tauri.app')}>⚡ Tauri v2 ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://svelte.dev')}>🔥 Svelte 5 Runes ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://typescriptlang.org')}>📘 TypeScript ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/yt-dlp/yt-dlp')}>🎬 yt-dlp Engine ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://www.gyan.dev/ffmpeg/builds')}>🎞️ FFmpeg & FFprobe ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/denoland/deno')}>🦕 Deno JS Runtime ↗</button>
          <button type="button" class="tech-chip" onclick={() => openHistoryUrl('https://github.com/wez/atomicparsley')}>🏷️ AtomicParsley ↗</button>
        </div>
      </div>


      <ul class="about-list">
        <li>Funzioni: <strong>Multilink, Playlist selettive, Taglio Sezioni, MP4 Compatibile (H.264/AAC), Sniffer invisibile, Cronologia, Sorgente integrato</strong></li>
        <li>Cartella binari: <code>%LOCALAPPDATA%\com.al.ytdlp-gui\bin</code></li>
        <li>Licenza: <strong>MIT Open Source</strong></li>
      </ul>

      <div style="margin-top: 0.9rem; display: flex; gap: 0.5rem; flex-wrap: wrap;">
        <button
          type="button"
          class="btn-requeue"
          style="display: inline-flex; align-items: center; gap: 0.45rem;"
          onclick={() => openHistoryUrl('https://github.com/leonia976/ytdlp-gui_2')}
        >
          <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/>
          </svg>
          <span>Apri su GitHub ↗</span>
        </button>

        <button
          type="button"
          class="btn-requeue"
          onclick={() => (activeTab = 'source')}
        >
          Ispeziona Codice Sorgente
        </button>
      </div>
    </div>
  {/if}
</main>
  {#if activeTab === 'ytdlp_docs'}
    <div style="display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; margin-bottom: 0.7rem; padding: 0 0.5rem;">
      <button
        type="button"
        class="btn-folder"
        style={activeInfoFlag === '--help' ? 'border-color: #a3e635; color: #a3e635;' : ''}
        disabled={!isReady || isLoadingYtdlpInfo}
        onclick={() => loadYtdlpInfo('--help')}
      >
        {isLoadingYtdlpInfo && activeInfoFlag === '--help' ? 'Caricamento...' : 'Opzioni'}
      </button>

      <button
        type="button"
        class="btn-folder"
        style={activeInfoFlag === '--list-extractors' ? 'border-color: #a3e635; color: #a3e635;' : ''}
        disabled={!isReady || isLoadingYtdlpInfo}
        onclick={() => loadYtdlpInfo('--list-extractors')}
      >
        {isLoadingYtdlpInfo && activeInfoFlag === '--list-extractors' ? 'Caricamento...' : 'Siti'}
      </button>

      {#if currentYtdlpRawInfo}
        <div style="position: relative; flex: 1; min-width: 220px; display: flex; align-items: center;">
          <input
            type="text"
            bind:value={ytdlpInfoSearch}
            placeholder="Cerca (es. cookies, mp4, youtube, rai)..."
            style="width: 100%; padding: 0.45rem 2rem 0.45rem 0.7rem; border-radius: 6px; border: 1px solid #333; background: #141414; color: #fff;"
          />
          {#if ytdlpInfoSearch}
            <button
              type="button"
              title="Cancella ricerca"
              onclick={() => (ytdlpInfoSearch = '')}
              style="position: absolute; right: 6px; background: transparent; border: none; color: #a3a3a3; cursor: pointer; padding: 2px 6px;"
            >
              ✕
            </button>
          {/if}
        </div>

        <button
          type="button"
          class="btn-folder"
          disabled={filteredYtdlpLines.length === 0}
          onclick={copyFilteredYtdlpInfo}
        >
          {copiedInfoText ? '✓ Copiato!' : 'Copia'}
        </button>
      {/if}
    </div>


    <!-- STATISTICHE E AREA TESTO CON EVIDENZIAZIONE -->
    {#if currentYtdlpRawInfo}
      <div style="display: flex; justify-content: space-between; align-items: center; font-size: 0.75rem; color: #a3a3a3; margin-bottom: 0.4rem; padding: 0 0.5rem;">
        <span>
          Comando attivo: <strong style="color: #e5e5e5;">{activeInfoFlag}</strong>
        </span>
        <span>
          {ytdlpInfoSearch.trim()
            ? `Trovate ${filteredYtdlpLines.length} righe su ${currentYtdlpRawInfo.split(/\r?\n/).length}`
            : `Totale: ${filteredYtdlpLines.length} righe`}
        </span>
      </div>

    <pre
  bind:this={infoPreContainer}
  style="width: calc(100% - 1rem); max-height: calc(100vh - 230px); margin: 0 0.5rem; overflow: auto; background: #0d0d0d; border: 1px solid #2a2a2a; border-radius: 6px; padding: 0.85rem; font-size: 0.78rem; line-height: 1.5; color: #e5e5e5; white-space: pre-wrap; word-break: break-word; user-select: text;"
>{#if highlightedYtdlpHtml}{@html highlightedYtdlpHtml}{:else}<span style="color: #737373;">Nessuna riga corrisponde a "{ytdlpInfoSearch}".</span>{/if}</pre>
{/if}
  {/if}



<style>
  .tech-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.28rem 0.65rem;
    background-color: #222222;
    border: 1px solid #3c3c3c;
    border-radius: 999px;
    color: #e0e0e0;
    font-size: 0.74rem;
    white-space: nowrap;
    font-family: inherit;
    cursor: pointer;
    transition: border-color 0.15s, color 0.15s;
  }

  .tech-chip:hover {
    border-color: #00ff66;
    color: #00ff66;
  }

  .tech-marquee {
    width: 100%;
    overflow: hidden;
    background-color: #141414;
    border: 1px solid #333333;
    border-radius: 4px;
    padding: 0.45rem 0;
    margin: 0.75rem 0;
    mask-image: linear-gradient(to right, transparent, black 8%, black 92%, transparent);
    -webkit-mask-image: linear-gradient(to right, transparent, black 8%, black 92%, transparent);
  }

  .tech-track {
    display: flex;
    gap: 0.65rem;
    width: max-content;
    animation: scroll-tech 22s linear infinite;
  }

  .tech-marquee:hover .tech-track {
    animation-play-state: paused;
  }

  .github-chip {
    background-color: #1b2838;
    border-color: #00ff66;
    color: #00ff66;
    cursor: pointer;
    font-weight: 600;
  }

  .github-chip:hover {
    background-color: #00ff66;
    color: #111111;
  }

  @keyframes scroll-tech {
    0% {
      transform: translateX(0);
    }
    100% {
      transform: translateX(-50%);
    }
  }

  :global(html),
  :global(body) {
    margin: 0;
    padding: 0;
    width: 100%;
    height: 100%;
    background-color: #161616;
    color: #e0e0e0;
    color-scheme: dark;
    font-family: 'Courier New', Courier, monospace;
    font-size: 15px;
    overflow-x: hidden;
  }

  /* Sblocca la larghezza massima del contenitore principale quando allarghi la finestra */
  :global(main),
  .container {
    width: 100%;
    max-width: 100% !important;
    box-sizing: border-box;
  }

  .history-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-shrink: 0;
  }

  .container {
    max-width: 760px;
    margin: 1.2rem auto;
    padding: 0 1rem;
  }

  .top-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem;
    margin-bottom: 0.9rem;
    flex-wrap: wrap;
  }

  h1 {
    margin: 0;
    font-size: 1.15rem;
    font-weight: 700;
    color: #00ff66;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }

  h1::before {
    content: '> ';
    color: #0f62fe;
  }

  .author {
    font-size: 0.76rem;
    font-weight: 400;
    color: #8d8d8d;
    text-transform: none;
    margin-left: 0.35rem;
  }

  .status-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    background: transparent;
    border: none;
    padding: 0.25rem 0;
    font-size: 0.8rem;
    color: #f5f50a; /* Giallo/ambra mentre controlla o scarica i binari */
    user-select: none;
  }

  .status-pill::before {
    content: '';
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background-color: currentColor;
    box-shadow: 0 0 6px currentColor;
    flex-shrink: 0;
  }

  .status-pill.ready {
    background: transparent;
    border: none;
    color: #9cf50a; /* Verde lime brillante */
  }

  /* Barra Tab */
  .tabs-nav {
    display: flex;
    gap: 0.25rem;
    border-bottom: 1px solid #393939;
    margin-bottom: 1rem;
  }

  .tab-btn {
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    color: #8d8d8d;
    padding: 0.55rem 0.9rem;
    font-family: inherit;
    font-size: 0.8rem;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    border-radius: 0;
  }

  .tab-btn:hover {
    color: #e0e0e0;
    background-color: #202020;
  }

  .tab-btn.active {
    color: #00ff66;
    border-bottom-color: #00ff66;
  }

  .tab-badge {
    background-color: #0f62fe;
    color: #ffffff;
    font-size: 0.68rem;
    padding: 0.08rem 0.42rem;
    border-radius: 999px;
    font-weight: 700;
  }

  /* Sniffer */
  .sniffer-bar {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.75rem;
  }

  input[type='text'] {
    flex: 1;
    padding: 0.5rem 0.65rem;
    background-color: #202020;
    color: #e0e0e0;
    border: 1px solid #393939;
    border-bottom: 1px solid #6f6f6f;
    border-radius: 3px;
    font-family: inherit;
    font-size: 0.78rem;
  }

  input[type='text']:focus {
    outline: 1px solid #00ff66;
  }

  .btn-sniffer {
    background-color: #7e22ce;
    color: #ffffff;
    border: none;
    font-weight: 700;
  }

  .btn-sniffer:hover {
    background-color: #9333ea;
  }

  .sniffed-panel {
    background-color: #1c1926;
    border: 1px solid #581c87;
    border-radius: 3px;
    padding: 0.6rem;
    margin-bottom: 0.8rem;
  }

  .sniffed-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.74rem;
    color: #d8b4fe;
    margin-bottom: 0.4rem;
  }

  .btn-clear-small {
    padding: 0.2rem 0.5rem;
    font-size: 0.7rem;
    background: #2e1065;
    color: #e9d5ff;
    border: 1px solid #6b21a8;
  }

  .sniffed-list {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    max-height: 110px;
    overflow-y: auto;
  }

  .sniffed-item {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    text-align: left;
    background: #14121b;
    border: 1px solid #3b0764;
    padding: 0.35rem 0.5rem;
    color: #f3e8ff;
    font-size: 0.72rem;
  }

  .sniffed-item:hover {
    border-color: #a855f7;
    background: #241b35;
  }

  .badge-type {
    background: #7e22ce;
    color: #fff;
    padding: 0.1rem 0.35rem;
    border-radius: 2px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .stream-url {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Download Form & Anteprima */
  .textarea-wrapper {
    margin-bottom: 0.7rem;
  }

  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 0.6rem;
    background-color: #202020;
    color: #00ff66;
    border: 1px solid #393939;
    border-bottom: 1px solid #6f6f6f;
    border-radius: 3px;
    font-family: inherit;
    font-size: 0.8rem;
    line-height: 1.4;
    resize: vertical;
  }

  textarea:focus {
    outline: 1px solid #00ff66;
    background-color: #262626;
  }

  .preview-strip {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    margin-bottom: 0.85rem;
    max-height: 220px;
    overflow-y: auto;
  }

  .controls-row {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  select,
  button {
    padding: 0.5rem 0.8rem;
    border-radius: 3px;
    font-family: inherit;
    font-size: 0.78rem;
    cursor: pointer;
  }

  select {
    background-color: #202020;
    color: #e0e0e0;
    border: 1px solid #393939;
    border-bottom: 1px solid #6f6f6f;
  }

  .action-buttons {
    display: flex;
    gap: 0.5rem;
    margin-left: auto;
  }

  .btn-start {
    background-color: #00cc52;
    color: #0a0a0a;
    border: none;
    font-weight: 700;
    text-transform: uppercase;
  }

  .btn-start:hover:not(:disabled) {
    background-color: #00ff66;
  }

  .btn-start:disabled {
    background-color: #2a2a2a;
    color: #666666;
    cursor: not-allowed;
  }

  .btn-stop {
    background-color: #da1e28;
    color: #ffffff;
    border: none;
    font-weight: 700;
    text-transform: uppercase;
  }

  .btn-folder {
    background-color: #202020;
    color: #e0e0e0;
    border: 1px solid #393939;
    border-bottom: 1px solid #6f6f6f;
  }

  .btn-folder:hover {
    border-color: #00ff66;
    color: #00ff66;
  }

  /* Progress & Terminal */
  .progress-box {
    margin-top: 1.1rem;
    background-color: #202020;
    padding: 0.85rem;
    border-radius: 3px;
    border: 1px solid #393939;
  }

  .bar-section {
    margin-bottom: 0.75rem;
  }

  .bar-header {
    display: flex;
    justify-content: space-between;
    font-size: 0.75rem;
    margin-bottom: 0.3rem;
    color: #c6c6c6;
  }

  .speed {
    color: #00ff66;
  }

  progress {
    width: 100%;
    height: 6px;
    accent-color: #00ff66;
  }

  .queue-progress {
    accent-color: #a855f7;
  }

  .log-terminal {
    margin-top: 0.4rem;
    background-color: #0a0a0a;
    color: #00e65c;
    border: 1px solid #333333;
    font-size: 0.72rem;
    line-height: 1.35;
    padding: 0.5rem 0.6rem;
    border-radius: 3px;
    min-height: 85px;
    max-height: 115px;
    overflow-y: auto;
    user-select: text;
    box-sizing: border-box;
  }



  .log-line {
    white-space: pre-wrap;
    word-break: break-word;
    margin-bottom: 2px;
  }

  /* History & Queue Cards */
  .section-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.78rem;
    color: #8d8d8d;
    margin-bottom: 0.8rem;
  }

  .btn-link-action {
    background: transparent;
    border: none;
    color: #8d8d8d;
    padding: 0.2rem 0.4rem;
    font-size: 0.76rem;
  }

  .btn-link-action:hover {
    color: #fa4d56;
    text-decoration: underline;
  }

  .empty-state {
    background-color: #202020;
    border: 1px dashed #393939;
    padding: 2rem;
    text-align: center;
    color: #6f6f6f;
    border-radius: 4px;
  }

  .cards-list {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
    max-height: 400px;
    overflow-y: auto;
  }

  .history-card {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    background-color: #202020;
    border: 1px solid #393939;
    border-radius: 6px;
    padding: 0.6rem;
  }

  .history-card.active-item {
    border-color: #00ff66;
    background-color: #18221b;
  }

  .thumb {
    width: 96px;
    height: 54px;
    object-fit: cover;
    border-radius: 4px;
    flex-shrink: 0;
    background-color: #111;
  }

  .thumb-placeholder {
    width: 96px;
    height: 54px;
    border-radius: 4px;
    background-color: #141414;
    border: 1px solid #333;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 0.68rem;
    color: #666;
    flex-shrink: 0;
  }

  .history-info {
    flex: 1;
    min-width: 0;
  }

  .history-title {
font-weight: 700;
color: #f4f4f4;
font-size: 0.82rem;
white-space: nowrap;
overflow: hidden;
text-overflow: ellipsis;
margin-bottom: 0.35rem;
}
.history-meta {
display: flex;
align-items: center;
gap: 0.4rem;
font-size: 0.72rem;
color: #8d8d8d;
flex-wrap: wrap;
}
.platform-badge {
background-color: rgba(15, 98, 254, 0.2);
color: #6ea6ff;
border: 1px solid rgba(15, 98, 254, 0.4);
padding: 0.08rem 0.45rem;
border-radius: 3px;
font-weight: 600;
}
.hdr-badge {
display: inline-block;
background-color: #f59e0b;
color: #000000;
font-weight: 700;
font-size: 0.65rem;
padding: 0.08rem 0.35rem;
border-radius: 3px;
margin-left: 0.35rem;
letter-spacing: 0.03em;
vertical-align: middle;
}
.btn-requeue {
background-color: #262626;
color: #00ff66;
border: 1px solid #393939;
font-size: 0.72rem;
padding: 0.35rem 0.6rem;
flex-shrink: 0;
}
.btn-requeue:hover {
border-color: #00ff66;
background-color: #1b241e;
}
.queue-num {
color: #00ff66;
font-weight: 700;
}
.badge-live {
background: #00cc52;
color: #0a0a0a;
padding: 0.1rem 0.4rem;
border-radius: 3px;
font-weight: 700;
}
/* Settings & About */
.settings-panel,
.about-panel {
background-color: #202020;
border: 1px solid #393939;
border-radius: 4px;
padding: 1.1rem;
display: flex;
flex-direction: column;
gap: 1rem;
}
.setting-row {
display: flex;
flex-direction: column;
gap: 0.35rem;
font-size: 0.78rem;
color: #c6c6c6;
}
.about-panel h2 {
margin: 0;
font-size: 1rem;
color: #00ff66;
}
.about-panel p {
margin: 0;
color: #c6c6c6;
font-size: 0.8rem;
}
.about-list {
margin: 0;
padding-left: 1.2rem;
color: #a8a8a8;
font-size: 0.76rem;
line-height: 1.7;
}
.dir-picker-group {
display: flex;
gap: 0.5rem;
align-items: center;
}
pre {
  width: calc(100% - 1rem);
  max-height: calc(100vh - 230px) !important;
  box-sizing: border-box;
}

.toggle-setting {
display: flex;
align-items: center;
gap: 0.6rem;
cursor: pointer;
user-select: none;
margin-top: 0.5rem;
font-size: 0.85rem;
color: #e0e0e0;
}
.toggle-setting input {
display: none;
}
.toggle-slider {
position: relative;
width: 38px;
height: 18px;
background-color: #2e2e2e;
border: 1px solid #444;
border-radius: 999px;
transition: background-color 0.2s, border-color 0.2s;
flex-shrink: 0;
}
.toggle-slider::before {
content: '';
position: absolute;
top: 2px;
left: 2px;
width: 14px;
height: 14px;
background-color: #a3a3a3;
border-radius: 50%;
transition: transform 0.2s, background-color 0.2s;
}
.toggle-setting input:checked + .toggle-slider {
background-color: #a3e635;
border-color: #a3e635;
}
.toggle-setting input:checked + .toggle-slider::before {
transform: translateX(18px);
background-color: #111;
}
.btn-clean-action {
background-color: #1f1f1f;
color: #e5e5e5;
border: 1px solid #3a3a3a;
border-radius: 6px;
padding: 0.55rem 1rem;
font-size: 0.85rem;
cursor: pointer;
transition: background-color 0.15s, border-color 0.15s, color 0.15s;
}
.btn-clean-action:hover:not(:disabled) {
background-color: #2a2a2a;
border-color: #a3e635;
color: #ffffff;
}
.btn-clean-action:disabled {
opacity: 0.45;
cursor: not-allowed;
}
</style>

