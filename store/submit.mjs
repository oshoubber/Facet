// Microsoft Store submission API. Only the credentialed jobs run this file from main.
import { appendFileSync, readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

const product = '9P7CVNHPFHWZ';
const service = 'https://manage.devcenter.microsoft.com';
const env = process.env;

function requireThat(ok, message) {
  if (!ok) throw new Error(message);
}

export function packageVersion(tag) {
  requireThat(/^v\d+\.\d+\.\d+$/.test(tag), 'Expected a stable release tag');
  const [major, minor, patch] = tag.slice(1).split('.').map(Number);
  const parts = [major + 1, minor, patch, 0];
  requireThat(parts.every(n => n <= 65535), 'Version exceeds MSIX limits');
  return parts.join('.');
}

function versionNumber(version) {
  requireThat(/^\d{1,5}(\.\d{1,5}){3}$/.test(version), 'Unexpected Store version');
  return version.split('.').reduce((v, part) => v * 65536n + BigInt(part), 0n);
}

function checkPrice(sub, tier) {
  const pricing = sub.pricing;
  requireThat(/^Tier\d+$/.test(tier) && pricing?.priceId === tier,
    'Expected the verified $2.99 base tier. Review pricing in Partner Center.');
  requireThat(!Object.keys(pricing.marketSpecificPricings || {}).length,
    'Custom market prices require manual review');
}

function checkPackage(sub) {
  const packages = sub.applicationPackages;
  requireThat(packages?.length === 1 && packages[0].architecture?.toLowerCase() === 'x64'
    && packages[0].fileStatus === 'Uploaded', 'Expected one published x64 package');
  return packages[0];
}

function submissionPath(id) {
  requireThat(typeof id === 'string' && /^\d+$/.test(id), 'Missing Store submission ID');
  return '/submissions/' + id;
}

async function verifyAndCommit(api, path, live, tier, filename, commit) {
  const saved = await api('GET', path);
  requireThat(submissionPath(saved.id) === path && saved.status === 'PendingCommit', 'Unexpected draft state');
  checkPrice(saved, tier);
  requireThat(isDeepStrictEqual(saved.pricing, live.pricing), 'Pricing changed in draft');
  const files = saved.applicationPackages.filter(p => p.fileStatus !== 'PendingDelete');
  requireThat(saved.targetPublishMode === 'Immediate' && files.length === 1 &&
    files[0].fileName === filename && ['PendingUpload', 'Uploaded'].includes(files[0].fileStatus),
    'Unexpected package or release mode after upload');
  if (!commit) {
    console.log('Draft ready for review. No certification requested.');
    return true;
  }
  await api('POST', path + '/commit');
  const result = await api('GET', path + '/status');
  requireThat(['CommitStarted', 'PreProcessing', 'Certification', 'Publishing',
    'PendingPublication', 'Release', 'Published'].includes(result.status), 'Check certification in Partner Center');
  console.log('Certification requested for ' + filename + '. Status: ' + result.status);
  return true;
}

export async function sync({ mode, tag, tier, api, upload, prepare, draftId }) {
  requireThat(['check', 'draft', 'auto', 'approve'].includes(mode), 'Unknown Store mode');
  const version = packageVersion(tag);
  const app = await api('GET', '');
  requireThat(app.id === product, 'Wrong Store product');
  if (mode === 'approve') {
    requireThat(draftId && app.pendingApplicationSubmission?.id === draftId, 'Wrong pending draft ID');
  } else if (app.pendingApplicationSubmission || !app.lastPublishedApplicationSubmission) {
    console.log('Waiting for first publication or an existing submission. No changes made.');
    return false;
  }
  const live = await api('GET', submissionPath(app.lastPublishedApplicationSubmission.id));
  requireThat(live.status === 'Published', 'Latest submission is not published');
  if (mode === 'check' && !tier) {
    const price = live.pricing?.priceId;
    requireThat(/^Tier\d+$/.test(price), 'Store did not return a usable base price tier');
    console.log('Published base tier: ' + price + '. Confirm $2.99 in Partner Center before pinning.');
    return false;
  }
  checkPrice(live, tier);
  const old = checkPackage(live);
  if (versionNumber(old.version) >= versionNumber(version)) {
    console.log('Store already has this package version or a newer one.');
    return false;
  }
  if (mode === 'check') return true;

  const filename = 'Facet-' + version + '-x64.msix';
  if (mode === 'approve') {
    return verifyAndCommit(api, submissionPath(draftId), live, tier, filename, true);
  }
  const bytes = prepare(filename, version);
  // Never adopt, delete or overwrite another submission. A conflict must stop here.
  const draft = await api('POST', '/submissions');
  const path = submissionPath(draft.id);
  console.log('Created draft ' + draft.id + '. If interrupted, review it before retrying.');
  const checkDraft = sub => {
    requireThat(sub.id === draft.id && sub.status === 'PendingCommit', 'Unexpected draft state');
    checkPrice(sub, tier);
    requireThat(isDeepStrictEqual(sub.pricing, live.pricing), 'Pricing changed in draft');
  };
  checkDraft(draft);
  const previous = checkPackage(draft);
  requireThat(previous.version === old.version && previous.fileName === old.fileName,
    'Published package changed during update');
  const uploadURL = new URL(draft.fileUploadUrl);
  requireThat(uploadURL.protocol === 'https:' && uploadURL.hostname.endsWith('.blob.core.windows.net'),
    'Unexpected upload destination');
  previous.fileStatus = 'PendingDelete';
  draft.applicationPackages.push({ fileName: filename, fileStatus: 'PendingUpload' });
  draft.targetPublishMode = 'Immediate';
  await api('PUT', path, draft);
  await upload(uploadURL, bytes);
  return verifyAndCommit(api, path, live, tier, filename, mode === 'auto');
}

// Do not print the signed blob URL, identity tokens or API response bodies.
async function request(label, url, options, json = true) {
  const response = await fetch(url, { ...options, redirect: 'error', signal: AbortSignal.timeout(120000) })
    .catch(() => { throw new Error(label + ' network failure'); });
  requireThat(response.ok, label + ' HTTP ' + response.status);
  if (json) return response.json().catch(() => { throw new Error(label + ' returned invalid JSON'); });
}

async function storeAPI() {
  const guid = /^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i;
  requireThat(guid.test(env.STORE_TENANT_ID) && guid.test(env.STORE_CLIENT_ID), 'Check Entra IDs');
  const url = new URL(env.ACTIONS_ID_TOKEN_REQUEST_URL);
  url.searchParams.set('audience', 'api://AzureADTokenExchange');
  const { value } = await request('GitHub identity', url, {
    headers: { Authorization: 'Bearer ' + env.ACTIONS_ID_TOKEN_REQUEST_TOKEN }
  });
  requireThat(value, 'Missing GitHub OIDC assertion');
  const token = await request('Entra authentication',
    'https://login.microsoftonline.com/' + env.STORE_TENANT_ID + '/oauth2/v2.0/token', {
      method: 'POST',
      body: new URLSearchParams({
        client_id: env.STORE_CLIENT_ID, scope: service + '/.default',
        grant_type: 'client_credentials', client_assertion: value,
        client_assertion_type: 'urn:ietf:params:oauth:client-assertion-type:jwt-bearer'
      })
    });
  requireThat(token.access_token, 'Missing Entra token');
  return (method, path, body) => request('Store ' + method + ' ' + path,
    service + '/v1.0/my/applications/' + product + path, {
      method, headers: { Authorization: 'Bearer ' + token.access_token, 'Content-Type': 'application/json' },
      body: JSON.stringify(body)
    }, method !== 'PUT' && !path.endsWith('/commit'));
}

export function prepare(filename, version) {
  const dir = 'dist/store/';
  const extract = (archive, ...args) => execFileSync('unzip', [...args, dir + archive], { encoding: 'utf8' });
  requireThat(extract('upload.zip', '-Z1').trim() === filename, 'Unexpected archive contents');
  const manifest = execFileSync('unzip', ['-p', dir + filename, 'AppxManifest.xml'], { encoding: 'utf8' });
  const identity = manifest.match(/<Identity\b[^>]+>/)?.[0] || '';
  for (const attr of ['Name="Almantix.Facet3DModelViewer"', 'Version="' + version + '"',
    'ProcessorArchitecture="x64"', 'Publisher="CN=6117006C-AB8F-4A47-82B0-3CF2C7A97A77"']) {
    requireThat(identity.includes(attr), 'MSIX identity mismatch');
  }
  return readFileSync(dir + 'upload.zip');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  requireThat(env.GITHUB_REPOSITORY === 'oshoubber/Facet' && env.GITHUB_REF === 'refs/heads/main',
    'Store access is restricted to the upstream main branch');
  const ready = await sync({
    mode: process.argv[2], tag: env.RELEASE_TAG, tier: env.STORE_PRICE_ID,
    api: await storeAPI(), prepare, draftId: env.DRAFT_ID,
    upload: (url, body) => request('Package upload', url, {
      method: 'PUT', headers: { 'x-ms-blob-type': 'BlockBlob', 'Content-Type': 'application/zip' }, body
    }, false)
  });
  appendFileSync(env.GITHUB_OUTPUT, 'ready=' + ready + '\n');
}
