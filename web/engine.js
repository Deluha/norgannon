// The engine in the browser: nor's own library as WebAssembly, for a visitor's own file.
//
// own.js runs this function in a worker that is made from its text, so it may use nothing from
// outside itself. If the browser starts no such worker, it runs on the page itself. It is never
// loaded from an address: a worker with an address did not obey the policy of the page.

/// `port` hears { start: file, code, size, name, lines, gone } once, and after that { rows } or { why }.
/// `gone` is the first and the last line to leave out, in a copy. The file itself is never changed.
/// With a `size` the code is packed, and unpack.js stands beside this function.
function engine(port) {
  const TOO_LONG = 2000; // characters of one line that are shown
  const tell = (kind, more, moved = []) => port.postMessage({ kind, ...more }, moved);
  const words = new TextDecoder();
  let nor = null;

  const ask = (what, line = 0) => {
    // Above 2 GB a place in the memory comes as a negative number.
    const length = nor.ask(what, line) >>> 0;
    return words.decode(new Uint8Array(nor.memory.buffer, nor.output() >>> 0, length));
  };

  /// Where each line from `first` to `last` begins and ends. UTF-16 has two bytes for a line end.
  function cut(bytes, [first, last]) {
    const isLittle = bytes[0] === 0xff && bytes[1] === 0xfe;
    const isWide = isLittle || (bytes[0] === 0xfe && bytes[1] === 0xff);
    const mark = isWide ? 2 : bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    const isEnd = (at) => !isWide || ((at - mark) % 2 === (isLittle ? 0 : 1) && bytes[isLittle ? at + 1 : at - 1] === 0);
    let [line, from, to] = [1, first === 1 ? mark : bytes.length, bytes.length];
    for (let at = bytes.indexOf(10, mark); at >= 0; at = bytes.indexOf(10, at + 1)) {
      if (!isEnd(at)) continue;
      const next = at + (isLittle ? 2 : 1);
      line += 1;
      if (line === first) from = next;
      if (line === last + 1) {
        to = next;
        break;
      }
    }
    const left = new Uint8Array(from + bytes.length - to);
    left.set(bytes.subarray(0, from));
    left.set(bytes.subarray(to), from);
    return left;
  }

  function start({ start: file, code, size, name, lines, gone }) {
    try {
      if (size) {
        code = unpack(new Uint8Array(code), size).buffer;
        tell('unpacked', { code });
      }
      const progress = (percent) => tell('progress', { percent });
      // Not WebAssembly.instantiate: in a worker of WebKit its promise was never kept, once in 80 times.
      nor = new WebAssembly.Instance(new WebAssembly.Module(code), { env: { progress } }).exports;
    } catch (error) {
      return tell('without', { error: String(error) });
    }
    let bytes = new Uint8Array(file);
    if (gone) bytes = cut(bytes, gone);
    const called = new TextEncoder().encode(name);
    const room = nor.input(called.length, bytes.length) >>> 0;
    const memory = new Uint8Array(nor.memory.buffer);
    memory.set(called, room);
    memory.set(bytes, room + called.length);
    bytes = null;
    const problem = nor.read(lines ? 1 : 0);
    if (problem) return tell('problem', { problem });
    return tell('read', { found: ask(0), report: ask(1), marks: ask(2) });
  }

  /// Lines as the screen of the command shows them, and the row of a table that each belongs to.
  const row = (line) => {
    const text = ask(4, line);
    const [first, last, sort] = JSON.parse(ask(5, line));
    return { line, first, last, sort, text: text.slice(0, TOO_LONG), cut: Math.max(text.length - TOO_LONG, 0) };
  };

  port.onmessage = ({ data }) => {
    try {
      if (data.start) start(data);
      else if (data.rows) tell('rows', { id: data.id, rows: data.rows.map(row) });
      else tell('why', { id: data.id, why: ask(3, data.why) });
    } catch (error) {
      tell('stopped', { error: String(error) });
    }
  };
  tell('ready');
}
