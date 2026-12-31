-- v1: one accepted program, not one preview, is a run.
CREATE TABLE runs (
 id INTEGER PRIMARY KEY,
 started_at TEXT NOT NULL, finished_at TEXT,
 ocd_version TEXT NOT NULL, language_version INTEGER NOT NULL,
 invocation TEXT NOT NULL, program TEXT NOT NULL,
 dry_run INTEGER NOT NULL, outcome TEXT NOT NULL,
 selected_count INTEGER NOT NULL, excluded_count INTEGER NOT NULL,
 changed_count INTEGER NOT NULL, completed_count INTEGER NOT NULL DEFAULT 0,
 undo_outcome TEXT
);
CREATE TABLE run_options (
 run_id INTEGER PRIMARY KEY REFERENCES runs ON DELETE CASCADE,
 root TEXT, mode TEXT NOT NULL, glob TEXT, extensions TEXT NOT NULL,
 recursive INTEGER NOT NULL, max_depth INTEGER,
 sort TEXT NOT NULL, reverse INTEGER NOT NULL, mix_dirs INTEGER NOT NULL,
 lexical INTEGER NOT NULL, case_sensitive INTEGER NOT NULL,
 use_git INTEGER NOT NULL, undo INTEGER NOT NULL, assume_yes INTEGER NOT NULL,
 verbosity TEXT NOT NULL
);
CREATE TABLE instructions (
 run_id INTEGER NOT NULL REFERENCES runs ON DELETE CASCADE,
 position INTEGER NOT NULL, kind TEXT NOT NULL, source TEXT NOT NULL, canonical TEXT,
 PRIMARY KEY(run_id,position)
) WITHOUT ROWID;
CREATE TABLE files (
 run_id INTEGER NOT NULL REFERENCES runs ON DELETE CASCADE,
 position INTEGER NOT NULL, kind TEXT NOT NULL,
 original_path TEXT NOT NULL, original_name TEXT NOT NULL, original_extension TEXT,
 edited_name TEXT, edit_method TEXT, token_order TEXT,
 final_path TEXT NOT NULL, final_name TEXT NOT NULL, final_extension TEXT,
 excluded INTEGER NOT NULL, changed INTEGER NOT NULL,
 outcome TEXT NOT NULL, date_source TEXT, move_position INTEGER,
 PRIMARY KEY(run_id,position)
) WITHOUT ROWID;
CREATE TABLE observations (
 run_id INTEGER NOT NULL, file_position INTEGER NOT NULL,
 instruction_position INTEGER NOT NULL, occurrence INTEGER NOT NULL,
 kind TEXT NOT NULL, value TEXT,
 PRIMARY KEY(run_id,file_position,instruction_position,kind,occurrence),
 FOREIGN KEY(run_id,file_position) REFERENCES files ON DELETE CASCADE,
 FOREIGN KEY(run_id,instruction_position) REFERENCES instructions ON DELETE CASCADE
) WITHOUT ROWID;
PRAGMA application_id=1329812557;
PRAGMA user_version=1;
