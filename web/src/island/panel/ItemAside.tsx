import { Fragment, useContext, useRef, useState } from "react";
import type { FeedItem } from "../../shared/feed";
import { fmtBytes } from "../../shared/size";
import { pinItems, thumbUrl } from "../api";
import { clipRows, clipWord, keptLine, kindOf, linkParts, retentionSentence, urlBreaks, whenLine } from "../state";
import { FileIcon, FilesContext, from } from "../common";
import { CardSheet, type Sheet } from "../cards/CardSheet";
import { Button, Icon, IconButton } from "../../ui";
import { useCopy } from "./shared";
import aside from "./Aside.module.css";

export function ItemAside({
  focus,
  boards,
  now,
  days,
  count,
}: {
  focus: FeedItem;
  boards: string[];
  now: number;
  days: number;
  count: number;
}) {
  const ctx = useContext(FilesContext);
  const [sheet, setSheet] = useState<Sheet>(null);
  const [problem, setProblem] = useState("");
  const more = useRef<HTMLButtonElement>(null);
  const copy = useCopy(focus.text);
  const link = !focus.file && kindOf(focus) === "link" ? linkParts(focus.text) : null;
  return (
    <>
      <div className={`${aside.stage} ${aside.view}`}>
        {focus.file ? (
          focus.file.thumb ? (
            <img className={aside.thumb} src={thumbUrl(focus.id)} alt={focus.file.name} decoding="async" />
          ) : (
            <div className={aside.fileFace}>
              <span className={aside.fileTile}>
                <FileIcon mime={focus.file.mime} />
              </span>
              <p className={aside.fileName}>{focus.file.name}</p>
            </div>
          )
        ) : link ? (
          <p className={aside.link}>
            <span className={aside.host}>{link.host}</span>
            {urlBreaks(link.rest).map((part, n) => (
              <Fragment key={n}>
                {part}
                <wbr />
              </Fragment>
            ))}
          </p>
        ) : (
          <p className={aside.text}>{focus.text}</p>
        )}
      </div>
      <h2 className={aside.title}>{focus.file ? focus.file.name : link ? link.host : "Text"}</h2>
      <dl className={aside.facts}>
        <dt>From</dt>
        <dd>{from(focus)}</dd>
        <dt>When</dt>
        <dd>{whenLine(focus.createdAt, now)}</dd>
        {focus.file && (
          <>
            <dt>Size</dt>
            <dd>{fmtBytes(focus.file.size)}</dd>
          </>
        )}
        <dt>Kept</dt>
        <dd>{keptLine(focus, days, count)}</dd>
        {focus.board && (
          <>
            <dt>Board</dt>
            <dd>{focus.board}</dd>
          </>
        )}
        {clipRows(focus, ctx.clips ?? {}, ctx.devices).map((r) => (
          <Fragment key={r.id}>
            <dt>On {r.name}</dt>
            <dd>{clipWord(r.state, r.here)}</dd>
          </Fragment>
        ))}
      </dl>
      <div className={aside.row}>
        {focus.file ? (
          focus.file.state === "done" && (
            <Button variant="primary" icon={<Icon name="eye" size={16} />} onClick={() => ctx.look(focus.id)}>
              View
            </Button>
          )
        ) : (
          <Button variant="primary" icon={<Icon name="copy" size={16} />} onClick={() => void copy.copy()}>
            {copy.copied ? "Copied" : "Copy"}
          </Button>
        )}
        <Button variant="glass" icon={<Icon name="pin" size={16} />} onClick={() => void pinItems([focus.id], !focus.pinned)}>
          {focus.pinned ? "Unpin" : "Pin"}
        </Button>
        <IconButton
          ref={more}
          label="More"
          kind="glass"
          aria-haspopup="menu"
          aria-expanded={sheet !== null}
          onClick={() => setSheet(sheet ? null : "menu")}
        >
          <Icon name="more" size={16} />
        </IconButton>
      </div>
      {copy.failed && (
        <p className={aside.status} role="status">
          Could not copy. Select the text and press Ctrl+C.
        </p>
      )}
      {problem && (
        <p className={aside.error} role="alert">
          {problem}
        </p>
      )}
      {sheet && <CardSheet item={focus} boards={boards} sheet={sheet} setSheet={setSheet} anchor={more} opener={more} onProblem={setProblem} />}
      <p className={aside.retain}>{retentionSentence(days, count)}</p>
    </>
  );
}
