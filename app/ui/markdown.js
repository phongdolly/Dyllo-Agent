/* Dyllo Agent - trinh hien thi markdown va to mau ma */
const MD = (() => {
  const esc = (s) => String(s == null ? '' : s)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

  const KEYWORDS = [
    'if', 'else', 'elif', 'for', 'while', 'def', 'return', 'class', 'import', 'from', 'as',
    'try', 'except', 'finally', 'with', 'lambda', 'pass', 'break', 'continue', 'and', 'or',
    'not', 'in', 'is', 'None', 'True', 'False', 'function', 'const', 'let', 'var', 'async',
    'await', 'new', 'this', 'export', 'default', 'typeof', 'null', 'undefined', 'true', 'false',
    'switch', 'case', 'throw', 'catch', 'extends', 'interface', 'type', 'pub', 'fn', 'mut',
    'use', 'impl', 'struct', 'enum', 'match', 'mod', 'self', 'Some', 'Ok', 'Err', 'crate',
    'package', 'func', 'go', 'defer', 'range', 'select', 'echo', 'set', 'then', 'fi', 'done',
    'esac', 'int', 'str', 'bool', 'float', 'void', 'public', 'private', 'static', 'final',
    'print', 'len', 'range'
  ].join('|');

  const HASH_LANGS = ['py', 'python', 'sh', 'bash', 'zsh', 'ps1', 'powershell', 'yaml', 'yml', 'toml', 'rb', 'r', 'dockerfile', 'ini', 'conf', 'cmd', 'bat'];

  function highlight(code, lang) {
    code = String(code == null ? '' : code);
    const l = String(lang || '').toLowerCase();
    const comment = HASH_LANGS.includes(l)
      ? '#[^\\n]*|\\/\\/[^\\n]*|\\/\\*[\\s\\S]*?\\*\\/|<!--[\\s\\S]*?-->'
      : '\\/\\/[^\\n]*|\\/\\*[\\s\\S]*?\\*\\/|<!--[\\s\\S]*?-->';
    const re = new RegExp(
      '(' + comment + ')|("(?:\\\\.|[^"\\\\\\n])*"|\'(?:\\\\.|[^\'\\\\\\n])*\'|`(?:\\\\.|[^`\\\\])*`)|\\b(\\d+(?:\\.\\d+)?)\\b|\\b(' + KEYWORDS + ')\\b',
      'g'
    );
    let out = '', last = 0, m;
    while ((m = re.exec(code))) {
      out += esc(code.slice(last, m.index));
      if (m[1]) out += '<span class="tok-com">' + esc(m[1]) + '</span>';
      else if (m[2]) out += '<span class="tok-str">' + esc(m[2]) + '</span>';
      else if (m[3]) out += '<span class="tok-num">' + esc(m[3]) + '</span>';
      else out += '<span class="tok-kw">' + esc(m[4]) + '</span>';
      last = re.lastIndex;
    }
    out += esc(code.slice(last));
    return out;
  }

  function inline(src) {
    const codes = [];
    let s = String(src).replace(/`([^`\n]+)`/g, (_, c) => {
      codes.push(c);
      return '\u0000' + (codes.length - 1) + '\u0000';
    });
    s = esc(s);
    s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>');
    s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
    s = s.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
    s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
    s = s.replace(/\u0000(\d+)\u0000/g, (_, i) => '<code class="inline">' + esc(codes[+i]) + '</code>');
    return s;
  }

  function render(src) {
    if (!src) return '';
    const lines = String(src).replace(/\r\n/g, '\n').split('\n');
    let html = '';
    let i = 0;
    const para = [];
    const flushPara = () => {
      if (para.length) {
        html += '<p>' + inline(para.join('\n')).replace(/\n/g, '<br>') + '</p>';
        para.length = 0;
      }
    };
    while (i < lines.length) {
      const line = lines[i];
      const fence = line.match(/^\s*```\s*([\w+#.-]*)\s*$/);
      if (fence) {
        flushPara();
        const lang = fence[1] || '';
        const buf = [];
        i++;
        while (i < lines.length && !/^\s*```\s*$/.test(lines[i])) {
          buf.push(lines[i]);
          i++;
        }
        i++;
        const code = buf.join('\n');
        html += '<div class="codeblock"><div class="cb-head"><span class="cb-lang">' + (esc(lang) || 'code') +
          '</span><button class="cb-copy" type="button">Sao chép</button></div><pre><code>' +
          highlight(code, lang) + '</code></pre></div>';
        continue;
      }
      const h = line.match(/^(#{1,4})\s+(.*)$/);
      if (h) {
        flushPara();
        const n = h[1].length;
        html += '<h' + n + '>' + inline(h[2]) + '</h' + n + '>';
        i++;
        continue;
      }
      if (/^\s*([-*_])\s*\1\s*\1[\s\-*_]*$/.test(line) && line.trim().length >= 3) {
        flushPara();
        html += '<hr>';
        i++;
        continue;
      }
      if (/^\s*>\s?/.test(line)) {
        flushPara();
        const buf = [];
        while (i < lines.length && /^\s*>\s?/.test(lines[i])) {
          buf.push(lines[i].replace(/^\s*>\s?/, ''));
          i++;
        }
        html += '<blockquote>' + render(buf.join('\n')) + '</blockquote>';
        continue;
      }
      if (/^\s*[-*+]\s+/.test(line)) {
        flushPara();
        let items = '';
        while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) {
          items += '<li>' + inline(lines[i].replace(/^\s*[-*+]\s+/, '')) + '</li>';
          i++;
        }
        html += '<ul>' + items + '</ul>';
        continue;
      }
      if (/^\s*\d+[.)]\s+/.test(line)) {
        flushPara();
        let items = '';
        while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) {
          items += '<li>' + inline(lines[i].replace(/^\s*\d+[.)]\s+/, '')) + '</li>';
          i++;
        }
        html += '<ol>' + items + '</ol>';
        continue;
      }
      if (line.includes('|') && i + 1 < lines.length &&
          /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(lines[i + 1])) {
        flushPara();
        const cells = (r) => r.trim().replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());
        html += '<table><thead><tr>' + cells(line).map((c) => '<th>' + inline(c) + '</th>').join('') + '</tr></thead><tbody>';
        i += 2;
        while (i < lines.length && lines[i].includes('|') && lines[i].trim() !== '') {
          html += '<tr>' + cells(lines[i]).map((c) => '<td>' + inline(c) + '</td>').join('') + '</tr>';
          i++;
        }
        html += '</tbody></table>';
        continue;
      }
      if (line.trim() === '') {
        flushPara();
        i++;
        continue;
      }
      para.push(line);
      i++;
    }
    flushPara();
    return html;
  }

  return { esc, render, highlight };
})();
