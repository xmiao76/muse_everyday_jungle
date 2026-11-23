// Identity unit tests: slug/filename/title derivation rules from the brief,
// plus self-consistency of the repo's own identity.json.
import assert from 'node:assert';
import { loadIdentity, validateIdentity, slugSegment, identityTitle, arenaFilename } from '../scripts/identity.mjs';

// Brief examples: `official` appends as the empty string in the name
// (metadata still stores `official`); a named provider is kept.
assert.equal(
  arenaFilename({ model: 'Claude-Opus-5.5', codeAgent: 'ClaudeCode', modelPlatform: 'official', gameVersion: '1.1.0' }),
  'claude-opus-5-5-claudecode-1.1.0.wasm',
);
assert.equal(
  identityTitle({ model: 'Claude-Opus-5.5', codeAgent: 'ClaudeCode', modelPlatform: 'official' }),
  'Claude-Opus-5.5 · ClaudeCode',
);
assert.equal(
  arenaFilename({ model: 'Claude-Opus-5.5', codeAgent: 'ClaudeCode', modelPlatform: 'SomeProvider', gameVersion: '1.1.0' }),
  'claude-opus-5-5-claudecode-someprovider-1.1.0.wasm',
);
assert.equal(
  identityTitle({ model: 'Claude-Opus-5.5', codeAgent: 'ClaudeCode', modelPlatform: 'SomeProvider' }),
  'Claude-Opus-5.5 · ClaudeCode · SomeProvider',
);

// Empty platform omits the segment (filename) and the suffix (title).
assert.equal(
  arenaFilename({ model: 'M', codeAgent: 'A', modelPlatform: '', gameVersion: '1.0.0' }),
  'm-a-1.0.0.wasm',
);
assert.equal(identityTitle({ model: 'M', codeAgent: 'A', modelPlatform: '' }), 'M · A');

// Edge cases: runs collapse, edges trimmed, case folded, version dots kept.
assert.equal(slugSegment('  DeepSeek   Harness!! '), 'deepseek-harness');
assert.equal(slugSegment('---a___b---'), 'a-b');
assert.equal(
  arenaFilename({ model: 'm', codeAgent: 'a', modelPlatform: 'My Provider 2.0', gameVersion: '2.0.1' }),
  'm-a-my-provider-2-0-2.0.1.wasm',
);

// The repo's own identity validates and derives the committed artifact name.
const id = loadIdentity();
assert.deepEqual(validateIdentity(id), [], `identity.json invalid: ${validateIdentity(id)}`);
console.log('identity:', JSON.stringify(id));
console.log('title:', identityTitle(id));
console.log('filename:', arenaFilename(id));
console.log('identity tests: ALL PASS');
