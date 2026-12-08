import { type FormEvent, useEffect, useRef, useState } from "react";
import { closeOnEscape } from "./dialogs";
import { forgetFileIcons } from "./fileIcons";
import { printable } from "./files";
import { useMessages } from "./i18n";
import { Icon } from "./icons";
import { type EditorEntry, type EditorList, listEditors, pickEditorProgram, saveEditors } from "./ipc";

const ALL = "*.*";

interface Props {
  onSaved: (list: EditorList) => void;
  onClose: () => void;
}

/** Mengisi atau mengubah satu editor. `null` = editor baru. */
interface Form {
  index: number | null;
  editor: EditorEntry;
}

/**
 * Daftar editor seperti di versi Java: berurutan, dan file dibuka dengan editor pertama yang mask-nya cocok. Program
 * dipilih lewat dialog native, dan yang baru disetujui lagi lewat dialog native saat disimpan.
 */
export function EditorsDialog({ onSaved, onClose }: Props) {
  const t = useMessages();
  const dialog = useRef<HTMLDialogElement>(null);
  const [editors, setEditors] = useState<EditorEntry[] | null>(null);
  const [found, setFound] = useState<string | null>(null);
  const [cursor, setCursor] = useState(0);
  const [form, setForm] = useState<Form | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const fail = (reason: unknown) => setProblem(printable(String(reason)));

  useEffect(() => {
    dialog.current?.showModal();
    listEditors().then(
      (list) => {
        setEditors(list.editors);
        setFound(list.found);
      },
      (reason: unknown) => setProblem(printable(String(reason))),
    );
  }, []);

  const list = editors ?? [];
  const selected = list[cursor];
  const move = (delta: number) => {
    const target = cursor + delta;
    const [current, other] = [list[cursor], list[target]];
    if (!current || !other) {
      return;
    }
    const next = [...list];
    next[cursor] = other;
    next[target] = current;
    setEditors(next);
    setCursor(target);
  };
  const remove = () => {
    if (selected) {
      setEditors(list.filter((_, index) => index !== cursor));
      setCursor(Math.max(0, Math.min(cursor, list.length - 2)));
    }
  };
  const save = () => {
    if (busy || editors === null) {
      return;
    }
    setBusy(true);
    setProblem(null);
    saveEditors(editors).then(
      (saved) => {
        forgetFileIcons();
        onSaved(saved);
        dialog.current?.close();
      },
      (reason: unknown) => {
        fail(reason);
        setBusy(false);
      },
    );
  };

  const escape = closeOnEscape(() => (form ? setForm(null) : dialog.current?.close()));
  return (
    <dialog
      ref={dialog}
      className="modal editors"
      aria-label={t.editors.title}
      tabIndex={escape.tabIndex}
      onKeyDown={(event) => {
        event.stopPropagation();
        escape.onKeyDown(event);
      }}
      onClose={(event) => {
        // React meneruskan event ini ke dialog Pengaturan, yang akan ikut tertutup.
        event.stopPropagation();
        onClose();
      }}
    >
      <h1>{form ? (form.index === null ? t.editors.addTitle : t.editors.editTitle) : t.editors.title}</h1>
      {form ? (
        <EditorForm
          form={form}
          taken={(name) =>
            list.some((other, index) => index !== form.index && other.name.toLowerCase() === name.trim().toLowerCase())
          }
          onError={fail}
          onCancel={() => setForm(null)}
          onDone={(editor) => {
            if (form.index === null) {
              setEditors([...list, editor]);
              setCursor(list.length);
            } else {
              setEditors(list.map((old, index) => (index === form.index ? editor : old)));
            }
            setForm(null);
            setProblem(null);
          }}
        />
      ) : (
        <>
          <p className="muted">{t.editors.intro}</p>
          <div className="editors-body">
            <div className="known-host-table editors-table">
              <div className="known-host-row known-host-head editors-row" aria-hidden="true">
                <span>{t.editors.columnName}</span>
                <span>{t.editors.columnMask}</span>
                <span>{t.editors.columnProgram}</span>
              </div>
              <div className="known-host-list" role="listbox" aria-label={t.editors.title} tabIndex={0}>
                {list.map((editor, index) => (
                  <div
                    key={editor.name}
                    className="known-host-row editors-row"
                    role="option"
                    aria-selected={index === cursor}
                    onClick={() => setCursor(index)}
                    onDoubleClick={() => setForm({ index, editor })}
                  >
                    <span>{printable(editor.name)}</span>
                    <span>{printable(editor.mask)}</span>
                    <span data-tip={printable(`${editor.program} ${editor.arguments}`)}>
                      {printable(editor.program)}
                      {editor.arguments && <small> {printable(editor.arguments)}</small>}
                    </span>
                  </div>
                ))}
                {editors && list.length === 0 && (
                  <p className="muted">{found ? t.editors.emptyFound(printable(found)) : t.editors.empty}</p>
                )}
              </div>
            </div>
            <div className="editors-buttons">
              <button
                type="button"
                className="button"
                onClick={() => setForm({ index: null, editor: { name: "", program: "", arguments: "", mask: ALL } })}
              >
                <Icon name="add" />
                {t.editors.add}
              </button>
              <button
                type="button"
                className="button"
                disabled={!selected}
                onClick={() => selected && setForm({ index: cursor, editor: selected })}
              >
                <Icon name="edit" />
                {t.editors.change}
              </button>
              <button type="button" className="button danger" disabled={!selected} onClick={remove}>
                <Icon name="delete" />
                {t.common.delete}
              </button>
              <button type="button" className="button" disabled={cursor <= 0 || !selected} onClick={() => move(-1)}>
                {t.editors.up}
              </button>
              <button
                type="button"
                className="button"
                disabled={cursor >= list.length - 1}
                onClick={() => move(1)}
              >
                {t.editors.down}
              </button>
            </div>
          </div>
          {problem && <p role="alert">{problem}</p>}
          <div className="form-actions">
            <button type="button" className="button primary" disabled={busy || editors === null} onClick={save}>
              {t.common.save}
            </button>
            <button type="button" className="button cancel" onClick={() => dialog.current?.close()}>
              {t.common.cancel}
            </button>
          </div>
        </>
      )}
    </dialog>
  );
}

interface FormProps {
  form: Form;
  taken: (name: string) => boolean;
  onError: (reason: unknown) => void;
  onCancel: () => void;
  onDone: (editor: EditorEntry) => void;
}

function EditorForm({ form, taken, onError, onCancel, onDone }: FormProps) {
  const t = useMessages();
  const [editor, setEditor] = useState(form.editor);
  const nameField = useRef<HTMLInputElement>(null);
  const change = (next: Partial<EditorEntry>) => setEditor((old) => ({ ...old, ...next }));
  const nameTaken = taken(editor.name);
  const valid = editor.name.trim() !== "" && editor.program !== "" && !nameTaken;

  useEffect(() => {
    nameField.current?.focus();
  }, []);

  const pick = () => {
    pickEditorProgram().then((program) => {
      if (program) {
        const file = program.split("\\").pop() ?? program;
        const stem = file.replace(/\.[^.]*$/, "");
        change({ program, name: editor.name.trim() ? editor.name : stem });
      }
    }, onError);
  };

  return (
    <form
      className="editor-form"
      onSubmit={(event: FormEvent) => {
        event.preventDefault();
        if (valid) {
          onDone(editor);
        }
      }}
    >
      <fieldset>
        <legend>{t.editors.sectionEditor}</legend>
        <label>
          {t.editors.name}
          <input
            ref={nameField}
            className="field"
            spellCheck={false}
            value={editor.name}
            onChange={(event) => change({ name: event.target.value })}
          />
        </label>
        {nameTaken && <small role="alert">{t.editors.nameTaken(printable(editor.name.trim()))}</small>}
        <label>
          {t.editors.program}
          <span className="editor-program">
            <input className="field" readOnly value={editor.program} placeholder={t.editors.programEmpty} />
            <button type="button" className="button" onClick={pick}>
              {t.editors.browse}
            </button>
          </span>
        </label>
        <label>
          {t.editors.arguments}
          <input
            className="field"
            spellCheck={false}
            placeholder="{file}"
            value={editor.arguments}
            onChange={(event) => change({ arguments: event.target.value })}
          />
        </label>
        <small className="muted">{t.editors.argumentsHint}</small>
      </fieldset>
      <fieldset>
        <legend>{t.editors.sectionAuto}</legend>
        <label>
          {t.editors.mask}
          <input
            className="field"
            spellCheck={false}
            value={editor.mask}
            onChange={(event) => change({ mask: event.target.value })}
          />
        </label>
        <small className="muted">{t.editors.maskHint}</small>
      </fieldset>
      <div className="form-actions">
        <button type="submit" className="button primary" disabled={!valid}>
          {t.editors.ok}
        </button>
        <button type="button" className="button cancel" onClick={onCancel}>
          {t.common.cancel}
        </button>
      </div>
    </form>
  );
}
