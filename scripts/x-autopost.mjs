import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

function percentEncode(str) {
  return encodeURIComponent(str).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
}

function buildOAuthHeader(method, baseUrl, extraParams, creds) {
  const oauthParams = {
    oauth_consumer_key: creds.apiKey,
    oauth_nonce: crypto.randomBytes(16).toString('hex'),
    oauth_signature_method: 'HMAC-SHA1',
    oauth_timestamp: Math.floor(Date.now() / 1000).toString(),
    oauth_token: creds.accessToken,
    oauth_version: '1.0',
  };

  const allParams = { ...oauthParams, ...extraParams };
  const sortedKeys = Object.keys(allParams).sort();
  const paramString = sortedKeys.map((k) => `${percentEncode(k)}=${percentEncode(String(allParams[k]))}`).join('&');

  const baseString = [
    method.toUpperCase(),
    percentEncode(baseUrl),
    percentEncode(paramString),
  ].join('&');

  const signingKey = `${percentEncode(creds.apiSecret)}&${percentEncode(creds.accessTokenSecret)}`;
  const signature = crypto.createHmac('sha1', signingKey).update(baseString).digest('base64');

  const headerParams = { ...oauthParams, oauth_signature: signature };
  const headerStr = Object.keys(headerParams)
    .sort()
    .map((k) => `${percentEncode(k)}="${percentEncode(String(headerParams[k]))}"`)
    .join(', ');

  return `OAuth ${headerStr}`;
}

async function uploadMedia(filePath, creds) {
  const uploadUrl = 'https://upload.twitter.com/1.1/media/upload.json';
  const buf = fs.readFileSync(filePath);
  const ext = path.extname(filePath).toLowerCase();
  const isVideo = ext === '.mp4';
  const mediaType = isVideo ? 'video/mp4' : 'image/png';
  const mediaCategory = isVideo ? 'tweet_video' : 'tweet_image';

  // 1. INIT
  const initParams = {
    command: 'INIT',
    total_bytes: buf.length.toString(),
    media_type: mediaType,
    media_category: mediaCategory,
  };
  const initRes = await fetch(uploadUrl, {
    method: 'POST',
    headers: {
      Authorization: buildOAuthHeader('POST', uploadUrl, initParams, creds),
      'Content-Type': 'application/x-www-form-urlencoded',
    },
    body: new URLSearchParams(initParams),
  });
  if (!initRes.ok) {
    throw new Error(`Media INIT failed (${initRes.status}): ${await initRes.text()}`);
  }
  const { media_id_string: mediaId } = await initRes.json();

  // 2. APPEND (1 MB chunks)
  const chunkSize = 1024 * 1024;
  let segmentIndex = 0;
  for (let offset = 0; offset < buf.length; offset += chunkSize) {
    const chunk = buf.subarray(offset, Math.min(offset + chunkSize, buf.length));
    const form = new FormData();
    form.append('command', 'APPEND');
    form.append('media_id', mediaId);
    form.append('segment_index', String(segmentIndex));
    form.append('media', new Blob([chunk], { type: mediaType }), path.basename(filePath));

    const appendRes = await fetch(uploadUrl, {
      method: 'POST',
      headers: {
        Authorization: buildOAuthHeader('POST', uploadUrl, {}, creds),
      },
      body: form,
    });
    if (!appendRes.ok) {
      throw new Error(`Media APPEND failed (${appendRes.status}): ${await appendRes.text()}`);
    }
    segmentIndex++;
  }

  // 3. FINALIZE
  const finParams = { command: 'FINALIZE', media_id: mediaId };
  const finRes = await fetch(uploadUrl, {
    method: 'POST',
    headers: {
      Authorization: buildOAuthHeader('POST', uploadUrl, finParams, creds),
      'Content-Type': 'application/x-www-form-urlencoded',
    },
    body: new URLSearchParams(finParams),
  });
  if (!finRes.ok) {
    throw new Error(`Media FINALIZE failed (${finRes.status}): ${await finRes.text()}`);
  }
  let finJson = await finRes.json();

  // 4. STATUS polling for video
  let attempts = 0;
  while (finJson.processing_info && finJson.processing_info.state !== 'succeeded' && attempts < 20) {
    if (finJson.processing_info.state === 'failed') {
      throw new Error(`Media processing failed: ${JSON.stringify(finJson.processing_info)}`);
    }
    const waitSecs = Math.min(5, finJson.processing_info.check_after_secs || 2);
    await new Promise((r) => setTimeout(r, waitSecs * 1000));
    const statusParams = { command: 'STATUS', media_id: mediaId };
    const statusUrl = `${uploadUrl}?${new URLSearchParams(statusParams).toString()}`;
    const statusRes = await fetch(statusUrl, {
      method: 'GET',
      headers: {
        Authorization: buildOAuthHeader('GET', uploadUrl, statusParams, creds),
      },
    });
    if (!statusRes.ok) break;
    finJson = await statusRes.json();
    attempts++;
  }

  return mediaId;
}

async function postTweet(text, mediaId, creds) {
  const tweetUrl = 'https://api.x.com/2/tweets';
  const payload = {
    text,
    ...(mediaId ? { media: { media_ids: [mediaId] } } : {}),
  };
  const res = await fetch(tweetUrl, {
    method: 'POST',
    headers: {
      Authorization: buildOAuthHeader('POST', tweetUrl, {}, creds),
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(payload),
  });
  const body = await res.text();
  if (!res.ok) {
    throw new Error(`Tweet failed (${res.status}): ${body}`);
  }
  return JSON.parse(body);
}

async function buildWarReport() {
  let leader = 'a rival commander';
  let pct = '15.0%';
  let isBoss = false;

  try {
    const res = await fetch('https://ketsuna.com/api/leaderboard');
    if (res.ok) {
      const data = await res.json();
      if (data.boss) {
        leader = data.boss.username;
        pct = `${Number(data.boss.territory_pct).toFixed(1)}%`;
        isBoss = true;
      } else if (data.players && data.players.length > 0) {
        leader = data.players[0].username;
        pct = `${Number(data.players[0].territory_pct).toFixed(1)}%`;
      }
    }
  } catch {
    // Fallback if offline
  }

  const dayIdx = Math.floor(Date.now() / 86_400_000);
  const templates = [
    `WAR REPORT // ${leader} controls ${pct} of the World Map${isBoss ? ' (SERVER BOSS)' : ''}. Capture their Capital and annex their entire empire. Play free in browser: https://ketsuna.com #indiegame #webgame #strategy`,
    `1 pixel can flip an entire empire. Build Cities, launch Naval Fleets across the Atlantic, and strike with Missiles in real time. No download: https://ketsuna.com #iogames #pixelwar #gaming`,
    `Naval invasion update is live on Ketsuna: build coastal Shipyards, deploy Frigates & Battleships, and storm enemy beaches. Join the War Room: https://ketsuna.com #webgames #strategy #indiedev`,
    `The World Map is expanding. ${leader} holds ${pct} right now — form a Coalition and take the lead. Play instantly: https://ketsuna.com #ketsuna #browsergame #wargame`,
  ];

  const mediaCandidates = [
    'promo/ketsuna_trailer_16x9.mp4',
    'promo/ketsuna_annexation_9x16.mp4',
    'promo/ketsuna_naval_invasion_9x16.mp4',
    'frontend/public/og-image.png',
  ].filter((p) => fs.existsSync(p));

  return {
    text: templates[dayIdx % templates.length].slice(0, 280),
    mediaPath: mediaCandidates.length > 0 ? mediaCandidates[dayIdx % mediaCandidates.length] : null,
  };
}

async function main() {
  const args = process.argv.slice(2);
  const dryRun = args.includes('--dry-run');
  const textIdx = args.indexOf('--text');
  const mediaIdx = args.indexOf('--media');

  const report = await buildWarReport();
  const text = textIdx !== -1 && args[textIdx + 1] ? args[textIdx + 1] : report.text;
  const mediaPath = mediaIdx !== -1 && args[mediaIdx + 1] ? args[mediaIdx + 1] : report.mediaPath;

  console.log('--- X AUTO-POST ---');
  console.log('Text:', text);
  console.log('Media:', mediaPath || '(none)');

  if (dryRun) {
    console.log('[DRY RUN] Skipping X API call.');
    return;
  }

  const creds = {
    apiKey: process.env.X_API_KEY,
    apiSecret: process.env.X_API_SECRET,
    accessToken: process.env.X_ACCESS_TOKEN,
    accessTokenSecret: process.env.X_ACCESS_TOKEN_SECRET,
  };

  if (!creds.apiKey || !creds.apiSecret || !creds.accessToken || !creds.accessTokenSecret) {
    throw new Error('Missing X_API_KEY, X_API_SECRET, X_ACCESS_TOKEN, or X_ACCESS_TOKEN_SECRET');
  }

  let mediaId = null;
  if (mediaPath && fs.existsSync(mediaPath)) {
    console.log('Uploading media...');
    mediaId = await uploadMedia(mediaPath, creds);
    console.log('Uploaded media_id:', mediaId);
  }

  const result = await postTweet(text, mediaId, creds);
  console.log('Posted tweet:', JSON.stringify(result));
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
