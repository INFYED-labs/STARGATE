import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync as read, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('../', import.meta.url)));
const dir = mkdtempSync('target/bootstrap-proof-');
const compiler = 'bootstrap/compiler.sg';
const seed = process.argv[2] ?? 'target/release/stargate';
const hash = path => createHash('sha256').update(read(path)).digest('hex');
const seedHash = hash(seed);
const log = [];
function report(text) { log.push(text); console.log(text); }
function save(name, bytes) {
    const path = `${dir}/${name}`;
    writeFileSync(path, bytes, { flag: 'wx' });
    return path;
}
function command(args, failure) {
    const [exe, ...rest] = args;
    const r = spawnSync(exe, rest, { timeout: 15000 });
    if (r.error) throw r.error;
    assert.equal(r.status, failure ? 1 : 0, `${args.join(' ')}: ${r.stderr}`);
    if (failure) {
        assert.match(String(r.stderr), failure);
        assert.equal(r.stdout.length, 0);
    }
    return r.stdout;
}
const vm = (...args) => [process.execPath, 'bootstrap/vm.mjs', ...args];
const rust = (src, data) => [seed, 'run', src, ...(data ? ['--data', data] : [])];
function raw(name, src, data) {
    const path = `${dir}/${name}`;
    command([...rust(src, data), '--out', path]);
    return path;
}
report(`${dir} ${process.version} ${process.platform}/${process.arch}`);
for (const path of [seed, compiler, 'bootstrap/vm.mjs']) report(`${hash(path)}  ${path}`);
const A = raw('A.bc', compiler, compiler);
const B = save('B.bc', command(vm(A, compiler)));
const C = save('C.bc', command(vm(B, compiler)));
for (const path of [A, B, C]) {
    assert.deepEqual(read(path), read(A));
    report(`${hash(path)}  ${path} (${read(path).length} bytes)`);
}
function compile(name, src) {
    const bc = save(`${name}.bc`, command(vm(C, src)));
    assert.deepEqual(read(bc), read(raw(`${name}.seed.bc`, compiler, src)));
    return bc;
}
function numeric(name, src, expected) {
    const bc = compile(name, src);
    for (const cmd of [rust(src), vm(bc)]) assert.equal(String(command(cmd)), `${expected}\n`);
    report(`${name}: ${expected} (Rust and SG1)`);
    return bc;
}
const swap = 'bootstrap/swap.sg';
const odd = numeric('odd', swap, 2307);
const even = numeric('even', save('even.sg', String(read(swap)).replace('23, 3', '23, 4')), 723);
assert.notDeepEqual(read(odd), read(even));
const reverse = 'bootstrap/reverse.sg';
const rev = compile('reverse', reverse);
for (const [name, data] of [['empty', Buffer.alloc(0)], ['binary', Buffer.from([255, 0, 10, 37, 128])]]) {
    const input = save(name, data);
    const expected = Buffer.from(data).reverse();
    assert.deepEqual(read(raw(`${name}.out`, reverse, input)), expected);
    assert.deepEqual(command(vm(rev, input)), expected);
    report(`reverse ${name}: ${expected.toString('hex') || '(empty)'} (Rust and SG1)`);
}
command(vm(rev), /missing data/);
const program = (name, rows) => save(`${name}.sg`, `gate main() -> int { ${rows} }\n`);
const branch = program('branch', '8 == (2 * 4) => give 42; _ => give 17;');
const original = numeric('branch', branch, 42);
// Change an actual code generation rule, not the executor or the input program.
const mutant = save('mutant.sg', String(read(compiler)).replace('t == "==" => give "=";', 't == "==" => give "!";'));
const changed = compile('mutant', mutant);
const altered = save('altered.bc', command(vm(changed, branch)));
assert.deepEqual(read(altered), read(raw('altered.seed.bc', mutant, branch)));
assert.notDeepEqual(read(original), read(altered));
assert.equal(String(command(vm(altered))), '17\n');
report('mutated == lowering only: same branch source now returns 17');
for (const [name, text, error] of [
    ['infix', '1 + 2 * 3', /fail 19/], ['open', '(1', /fail 20/], ['missing', '', /fail 21/],
]) {
    const src = program(name, `_ => give ${text};`);
    for (const cmd of [rust(compiler, src), vm(C, src)]) command(cmd, error);
    report(`compile rejection ${name}: ${error}`);
}
for (const [name, rows, error] of [
    ['zero', '_ => give 1 / 0;', /division trap/],
    ['fail', '_ => fail 71;', /fail 71/],
    ['overflow', '_ => give parse("9223372036854775807") + 1;', /expected i64/],
]) command(vm(compile(name, program(name, rows))), error);
command(vm(save('truncated.bc', read(A).subarray(0, -1))), /invalid bytecode/);
command(vm(compiler), /bad magic/);
const loop = save('loop.sg', 'gate spin(i: int) -> int { i < 0 => give i; _ => next(i); } gate main() -> int { _ => give spin(0); }');
command(vm(compile('loop', loop)), /fuel exhausted/);
assert.equal(hash(seed), seedHash, 'seed changed during test');
report('PASS: fixed point, differential runs, compiler mutation, rejection and runtime traps');
save('evidence.txt', `${log.join('\n')}\n`);
