import React from 'react';

interface FormattedAnswerProps {
  text: string;
  className?: string;
}

function renderInline(line: string): React.ReactNode[] {
  const tokens: React.ReactNode[] = [];
  // Matches **bold**, *italic*, or [label](https://...)
  const pattern = /(\*\*[^*]+\*\*|\*[^*\n]+\*|\[[^\]]+\]\(https?:\/\/[^)]+\))/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = pattern.exec(line)) !== null) {
    if (match.index > lastIndex) {
      tokens.push(line.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith('**') && token.endsWith('**')) {
      tokens.push(
        <strong key={`b-${key++}`} className="font-semibold">
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith('*') && token.endsWith('*') && token.length > 2) {
      tokens.push(
        <em key={`i-${key++}`} className="italic">
          {token.slice(1, -1)}
        </em>
      );
    } else {
      const linkMatch = token.match(/^\[([^\]]+)\]\((https?:\/\/[^)]+)\)$/);
      if (linkMatch) {
        tokens.push(
          <a
            key={`a-${key++}`}
            href={linkMatch[2]}
            target="_blank"
            rel="noopener noreferrer"
            className="underline decoration-[#16834A] dark:decoration-[#8BCB55] hover:opacity-80"
          >
            {linkMatch[1]}
          </a>
        );
      } else {
        tokens.push(token);
      }
    }
    lastIndex = match.index + token.length;
  }

  if (lastIndex < line.length) {
    tokens.push(line.slice(lastIndex));
  }
  return tokens;
}

export const FormattedAnswer: React.FC<FormattedAnswerProps> = ({ text, className = '' }) => {
  const lines = (text || '').split(/\r?\n/);
  const blocks: React.ReactNode[] = [];
  let listItems: string[] = [];

  const flushList = (keyPrefix: string) => {
    if (listItems.length === 0) return;
    blocks.push(
      <ul key={keyPrefix} className="space-y-1.5 pl-1">
        {listItems.map((item, idx) => (
          <li key={`${keyPrefix}-${idx}`} className="flex items-start gap-2 leading-relaxed">
            <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
            <span>{renderInline(item)}</span>
          </li>
        ))}
      </ul>
    );
    listItems = [];
  };

  lines.forEach((rawLine, idx) => {
    const trimmed = rawLine.trim();
    if (!trimmed) {
      flushList(`ul-${idx}`);
      return;
    }

    if (/^(-{3,}|\*{3,})$/.test(trimmed)) {
      flushList(`ul-${idx}`);
      blocks.push(
        <hr
          key={`hr-${idx}`}
          className="my-2 border-[#123D2A]/12 dark:border-[#C9A44C]/25"
        />
      );
      return;
    }

    if (trimmed.startsWith('### ') || trimmed.startsWith('## ') || trimmed.startsWith('# ')) {
      flushList(`ul-${idx}`);
      const headingText = trimmed.replace(/^#{1,3}\s+/, '');
      blocks.push(
        <h4
          key={`h-${idx}`}
          className="pt-1.5 font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#8BCB55]"
        >
          {renderInline(headingText)}
        </h4>
      );
      return;
    }

    if (trimmed.startsWith('- ') || trimmed.startsWith('* ') || /^\d+\.\s+/.test(trimmed)) {
      const cleaned = trimmed.replace(/^(-|\*|\d+\.)\s+/, '');
      listItems.push(cleaned);
      return;
    }

    flushList(`ul-${idx}`);
    blocks.push(
      <p key={`p-${idx}`} className="leading-relaxed">
        {renderInline(trimmed)}
      </p>
    );
  });

  flushList('ul-end');

  return <div className={`space-y-2 ${className}`}>{blocks}</div>;
};
