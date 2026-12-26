import { test } from 'node:test';
import assert from 'node:assert/strict';
import { packageVersion, sync } from './submit.mjs';

function scenario(mode = 'auto') {
  const app = { id: '9P7CVNHPFHWZ', lastPublishedApplicationSubmission: { id: '1' } };
  const live = {
    id: '1', status: 'Published', pricing: { priceId: 'Tier123', marketSpecificPricings: {} },
    applicationPackages: [{ fileName: 'old.msix', fileStatus: 'Uploaded', architecture: 'X64', version: '1.3.0.0' }]
  };
  const writes = [];
  let draft;
  const options = {
    mode, tag: 'v0.3.1', tier: 'Tier123',
    prepare(filename, version) {
      assert.equal(filename, 'Facet-1.3.1.0-x64.msix');
      assert.equal(version, '1.3.1.0');
      return 'package';
    },
    async api(method, path, data) {
      if (method !== 'GET') writes.push(method + ' ' + path);
      switch (method + ' ' + path) {
        case 'GET ': return app;
        case 'GET /submissions/1': return live;
        case 'POST /submissions':
          draft = { ...structuredClone(live), id: '2', status: 'PendingCommit',
            fileUploadUrl: 'https://example.blob.core.windows.net/files/example' };
          return structuredClone(draft);
        case 'PUT /submissions/2':
          assert.equal(data.applicationPackages[0].fileStatus, 'PendingDelete');
          assert.equal(data.applicationPackages[1].fileStatus, 'PendingUpload');
          draft = structuredClone(data);
          return;
        case 'GET /submissions/2': return draft;
        case 'POST /submissions/2/commit': return;
        case 'GET /submissions/2/status': return { status: 'CommitStarted' };
        default: assert.fail(method + ' ' + path);
      }
    },
    async upload(url, bytes) {
      assert.equal(bytes, 'package');
      writes.push('upload');
    }
  };
  return { app, live, options, writes, draft: () => draft };
}

test('release version to Store version', () => {
  assert.equal(packageVersion('v0.3.0'), '1.3.0.0');
  for (const tag of ['v65535.1.0', 'v0.4.0-rc', 'latest']) assert.throws(() => packageVersion(tag));
});

test('check never writes and existing work is left alone', async () => {
  const s = scenario('check');
  assert.equal(await sync(s.options), true);
  s.options.mode = 'auto';
  s.app.pendingApplicationSubmission = { id: '3' };
  assert.equal(await sync(s.options), false);
  delete s.app.pendingApplicationSubmission;
  s.live.applicationPackages[0].version = '1.3.1.1';
  assert.equal(await sync(s.options), false);
  delete s.app.lastPublishedApplicationSubmission;
  assert.equal(await sync(s.options), false);
  assert.deepEqual(s.writes, []);
});

test('never create a draft on unverified pricing or app mismatch', async () => {
  const s = scenario();
  for (const value of ['Base', 'Free', null, 'Tier124', '']) {
    s.live.pricing.priceId = value;
    await assert.rejects(sync(s.options), /base tier/);
  }
  s.live.pricing.priceId = s.options.tier;
  s.live.pricing.marketSpecificPricings.US = 'Free';
  await assert.rejects(sync(s.options), /market prices/);
  s.app.id = 'wrong';
  await assert.rejects(sync(s.options), /Wrong Store product/);
  assert.deepEqual(s.writes, []);
});

test('draft and auto share checks but only auto commits', async () => {
  for (const mode of ['draft', 'auto']) {
    const s = scenario(mode);
    await sync(s.options);
    const expected = ['POST /submissions', 'PUT /submissions/2', 'upload'];
    if (mode === 'auto') expected.push('POST /submissions/2/commit');
    assert.deepEqual(s.writes, expected);
  }
});

test('approval requires the exact reviewed draft and release', async () => {
  const s = scenario('draft');
  await sync(s.options);
  s.app.pendingApplicationSubmission = { id: '2' };
  s.options.mode = 'approve';
  await assert.rejects(sync({ ...s.options, draftId: '3' }), /Wrong pending draft ID/);
  await assert.rejects(sync({ ...s.options, draftId: '2', tag: 'v0.3.2' }), /Unexpected package/);
  assert.equal(s.writes.length, 3);
  await sync({ ...s.options, draftId: '2' });
  assert.equal(s.writes.at(-1), 'POST /submissions/2/commit');
});

test('never commit if the price or package changed during upload', async () => {
  for (const change of [
    d => { d.pricing.priceId = 'Free'; },
    d => { d.pricing.trialPeriod = 'SevenDays'; },
    d => { d.applicationPackages[1].fileName = 'other.msix'; }
  ]) {
    const s = scenario();
    s.options.upload = async () => change(s.draft());
    await assert.rejects(sync(s.options), /base tier|Pricing changed|Unexpected package/);
    assert.deepEqual(s.writes, ['POST /submissions', 'PUT /submissions/2']);
  }
});
