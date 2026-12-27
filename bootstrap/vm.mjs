// SG1 stack machine. The optional data grant is opaque to the host.
import { readFileSync, writeFileSync, statSync } from 'node:fs';

function check(ok, message = 'invalid bytecode') {
    if (!ok) throw new Error(message);
}
function load(path) {
    check(statSync(path).size <= 65536, 'file too large');
    const b = readFileSync(path);
    check(b.length <= 65536, 'file too large');
    return b;
}
function decode(b) {
    let pc = 0;
    function take(n) {
        check(pc + n <= b.length, 'truncated bytecode');
        pc += n;
        return b.subarray(pc - n, pc);
    }
    check(take(3).equals(Buffer.from('SG1')), 'bad magic');
    const gates = new Map();
    let gate, branch;
    while (pc < b.length) {
        const op = take(1).toString('latin1');
        let x;
        if ('GPLSCB'.includes(op)) {
            x = take(take(1)[0]);
            if (op !== 'B') x = x.toString('latin1');
        } else if (op === 'I') x = BigInt(take(2).readUInt16BE());
        else check('TZ+-*/%=!<>[]?RNFE'.includes(op), 'unknown opcode');
        if (op === 'G') {
            check(!gate && !gates.has(x));
            gate = { params: [], code: [] };
            gates.set(x, gate);
        } else if (op === 'P') {
            check(gate && !gate.code.length && gate.params.length < 128);
            gate.params.push(x);
        } else if (op === 'E') {
            check(gate && !branch);
            gate = undefined;
        } else {
            check(gate);
            const ins = { op, x };
            gate.code.push(ins);
            if (op === '?') {
                check(!branch);
                branch = ins;
            } else if ('RNF'.includes(op)) {
                check(branch);
                branch.x = gate.code.length;
                branch = undefined;
            }
        }
    }
    check(!gate && gates.has('main'));
    return gates;
}

function int(x) {
    check(typeof x === 'bigint' && BigInt.asIntN(64, x) === x, 'expected i64');
    return x;
}
function index(x, max) {
    check(int(x) >= 0n && x <= max, 'out of bounds');
    return Number(x);
}
function bytes(x) {
    check(Buffer.isBuffer(x), 'expected bytes');
    return x;
}
function binary(op, a, b) {
    if (op === '=' || op === '!') {
        check(typeof a === typeof b, 'mixed equality');
        const equal = Buffer.isBuffer(a) ? a.equals(b) : a === b;
        return op === '=' ? equal : !equal;
    }
    int(a); int(b);
    switch (op) {
        case '+': return int(a + b);
        case '-': return int(a - b);
        case '*': return int(a * b);
        case '/': case '%':
            check(b !== 0n && !(a === -(1n << 63n) && b === -1n), 'division trap');
            return op === '/' ? a / b : a % b;
        case '<': return a < b;
        case '>': return a > b;
        case '[': return a <= b;
        case ']': return a >= b;
        default: throw new Error('unknown operation');
    }
}
function run(gates, data) {
    let fuel = 100000, steps = 5000000, budget = 16777216;
    function charge(n) {
        budget -= n;
        check(n <= 65536 && budget >= 0, 'byte budget');
    }
    const primitives = new Map(Object.entries({
        data() { check(data !== undefined, 'missing data'); return data; },
        len(s) { return BigInt(bytes(s).length); },
        at(s, i) { return BigInt(bytes(s)[index(i, s.length - 1)]); },
        byte(i) { return Buffer.from([index(i, 255)]); },
        slice(s, l, h) { return bytes(s).subarray(index(l, int(h)), index(h, s.length)); },
        join(a, b) {
            charge(bytes(a).length + bytes(b).length);
            return Buffer.concat([a, b]);
        },
        contains(a, b) {
            charge(bytes(a).length);
            return a.includes(bytes(b));
        },
        parse(s) {
            charge(bytes(s).length);
            const text = s.toString('latin1');
            check(/^[+-]?[0-9]+$/.test(text), 'invalid integer');
            return int(BigInt(text));
        },
        decimal(x) { return Buffer.from(int(x).toString()); },
    }));
    function invoke(gate, args, depth) {
        check(depth <= 128 && args.length === gate.params.length, 'invalid call');
        again: for (;;) {
            check(--fuel >= 0, 'fuel exhausted');
            const slots = new Map(gate.params.map((name, i) => [name, args[i]]));
            const stack = [];
            function pop() { check(stack.length, 'stack underflow'); return stack.pop(); }
            for (let pc = 0; pc < gate.code.length;) {
                check(--steps >= 0 && stack.length <= 1024, 'instruction or stack limit');
                const { op, x } = gate.code[pc++];
                switch (op) {
                    case 'I': case 'B': stack.push(x); break;
                    case 'T': case 'Z': stack.push(op === 'T'); break;
                    case 'L': check(slots.has(x), `unbound ${x}`); stack.push(slots.get(x)); break;
                    case 'S': check(stack.length === 1 && !slots.has(x)); slots.set(x, pop()); break;
                    case 'C': {
                        const fn = primitives.get(x), callee = gates.get(x);
                        check(fn || callee, `unknown call ${x}`);
                        const n = fn ? fn.length : callee.params.length;
                        check(stack.length >= n);
                        const argv = stack.splice(stack.length - n, n);
                        stack.push(fn ? fn(...argv) : invoke(callee, argv, depth + 1));
                        break;
                    }
                    case '?': {
                        const cond = pop();
                        check(!stack.length && typeof cond === 'boolean', 'invalid guard');
                        if (!cond) pc = x;
                        break;
                    }
                    case 'N': check(stack.length === gate.params.length); args = stack; continue again;
                    case 'R': check(stack.length === 1); return pop();
                    case 'F': throw new Error(`fail ${int(pop())}`);
                    default: {
                        const b = pop(), a = pop();
                        if (Buffer.isBuffer(a)) charge(a.length);
                        stack.push(binary(op, a, b));
                    }
                }
            }
            throw new Error('no selected arm');
        }
    }
    return invoke(gates.get('main'), [], 0);
}

try {
    const [file, input] = process.argv.slice(2);
    check(file && process.argv.length <= 4, 'usage: node vm.mjs FILE.bc [DATA]');
    const result = run(decode(load(file)), input ? load(input) : undefined);
    writeFileSync(1, Buffer.isBuffer(result) ? result : `${int(result)}\n`);
} catch (e) {
    console.error(`SG1: ${e.message}`);
    process.exitCode = 1;
}
