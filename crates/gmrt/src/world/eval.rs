//! GML evaluation entry points: expressions, instance code, scripts, event dispatch.

use super::*;

impl World {
    /// Evaluate one GML expression in the current instance's scope. This is
    /// what the runner does to an action's parameter text before dispatch.
    pub fn eval_expression(&mut self, source: &str) -> Result<Value, Error> {
        // Parse once per distinct text. The runner compiles an action's
        // parameter when it loads the room; the port reads GML text, so this
        // is the equivalent cache (the same shape as `code_cache`).
        let key = source.trim();
        // The one-entry memo first: an object's instances evaluate the same
        // parameter text back to back, so the stored copy usually compares
        // equal without hashing into the map.
        let last = self
            .last_expr
            .borrow()
            .as_ref()
            .filter(|(text, _)| text == key)
            .map(|(_, expr)| std::rc::Rc::clone(expr));
        // Bound before the match: a scrutinee temporary would keep the
        // borrow alive into the arms and panic on the insert below.
        let cached = self.expr_cache.borrow().get(key).cloned();
        let expr = match last {
            Some(expr) => expr,
            None => match cached {
                Some(expr) => {
                    *self.last_expr.borrow_mut() =
                        Some((key.to_string(), std::rc::Rc::clone(&expr)));
                    expr
                }
                None => {
                    let expr = std::rc::Rc::new(gmvm::parser::parse_expression(key)?);
                    self.expr_cache
                        .borrow_mut()
                        .insert(key.to_string(), std::rc::Rc::clone(&expr));
                    *self.last_expr.borrow_mut() =
                        Some((key.to_string(), std::rc::Rc::clone(&expr)));
                    expr
                }
            },
        };
        let scripts = self.scripts.clone();
        let scope = self.take_scope();
        let mut interp = gmvm::interp::Interp::new(self);
        interp.scripts = scripts;
        interp.vars = scope;
        let result = interp.eval(&expr);
        let mut scope = std::mem::replace(&mut interp.vars, gmvm::scope::Scope::new());
        self.return_scope(&mut scope);
        result
    }

    /// A pooled interpreter scope, reset to fresh state, or a new one.
    fn take_scope(&mut self) -> gmvm::scope::Scope {
        match self.interp_pool.pop() {
            Some(mut scope) => {
                scope.reset();
                scope
            }
            None => gmvm::scope::Scope::new(),
        }
    }

    fn return_scope(&mut self, scope: &mut gmvm::scope::Scope) {
        if self.interp_pool.len() < 8 {
            self.interp_pool
                .push(std::mem::replace(scope, gmvm::scope::Scope::new()));
        }
    }

    /// Dispatch one event family/sub-event to one instance, restoring `self`
    /// afterwards. The room loader uses it for Create and Game Start.
    pub fn dispatch_event(&mut self, id: i32, group: u32, kind: u32) -> Result<Value, Error> {
        let saved = self.self_id;
        let result = crate::events::dispatch(self, id, group, kind);
        self.self_id = saved;
        result.map(|_| Value::Real(0.0))
    }

    /// Run GML with the current instance bound: a code action's body or an
    /// `execute_string` call.
    pub fn run_instance_code(&mut self, source: &str) -> Result<Value, Error> {
        self.run_instance_code_with_args(source, &[])
    }

    /// Like `run_instance_code`, with `args` bound as `argument0..15` (the
    /// runner's execute_string saves/restores its argument registers and binds
    /// the extra arguments this way).
    pub fn run_instance_code_with_args(
        &mut self,
        source: &str,
        args: &[gmvm::value::Value],
    ) -> Result<Value, Error> {
        // The runner compiles a code action once at load; the port parses on
        // first run and reuses the program after that, because the source of a
        // code action never changes at runtime.
        //
        // No source rewriting. The runner's draw state is global and the game
        // never calls `draw_set_halign` (`DAT_0058f2b4` is 0 in the image), so
        // SCOREKEEP's overhead name is drawn left-aligned at `Monkey.x+25`,
        // exactly like every other `draw_text` the game makes.
        let program = self.program_for(source)?;
        let scripts = self.scripts.clone();
        let scope = self.take_scope();
        let mut interp = gmvm::interp::Interp::new(self);
        interp.scripts = scripts;
        interp.vars = scope;
        if !args.is_empty() {
            interp.vars.push_frame(gmvm::interp::argument_frame(args));
        }
        let result = interp.run(&program);
        let stmt = interp.current_stmt;
        let mut scope = std::mem::replace(&mut interp.vars, gmvm::scope::Scope::new());
        self.return_scope(&mut scope);
        if result == Err(Error::DialogPending) && self.pending_dialog.is_none() {
            // Asked from inside a DnD action list? The runner returns into
            // that list and keeps running its remaining actions once the
            // dialog closes; carry the list so resume finishes it.
            let list_continuation = self
                .dialog_action_list
                .map(|(object, list)| (object, list, self.dialog_action_cursor));
            self.pending_dialog = Some(crate::message::PendingDialog {
                self_id: self.self_id,
                other_id: self.other_id,
                event: self.current_event,
                program: Some(std::rc::Rc::clone(&program)),
                index: stmt,
                object: 0,
                list: 0,
                action: 0,
                is_action_list: false,
                list_continuation,
            });
        }
        result
    }

    /// The parsed program for a piece of GML, parsing it on first use.
    fn program_for(&self, source: &str) -> Result<std::rc::Rc<Vec<gmvm::ast::Stmt>>, Error> {
        // The one-entry memo first (see `last_code`): a code action runs for
        // every instance of its object in a row, and hashing a whole
        // program's text per instance was the map's main cost.
        if let Some((text, program)) = self.last_code.borrow().as_ref() {
            if text == source {
                return Ok(std::rc::Rc::clone(program));
            }
        }
        if let Some(hit) = self.code_cache.borrow().get(source) {
            let hit = std::rc::Rc::clone(hit);
            *self.last_code.borrow_mut() = Some((source.to_string(), std::rc::Rc::clone(&hit)));
            return Ok(hit);
        }
        // A malformed GML fragment is a typed runner error, not a panic that
        // takes down the whole frame (G1: no silent skips, no aborts).
        let parsed = std::rc::Rc::new(gmvm::parser::parse(source)?);
        self.code_cache
            .borrow_mut()
            .insert(source.to_string(), std::rc::Rc::clone(&parsed));
        *self.last_code.borrow_mut() = Some((source.to_string(), std::rc::Rc::clone(&parsed)));
        Ok(parsed)
    }

    /// Run a piece of GML with no instance bound: the room's creation code.
    /// In the runner this is the room's `code` string, compiled and run once
    /// when the room is entered.
    pub fn run_code(&mut self, source: &str) -> Result<Value, Error> {
        let program = std::rc::Rc::new(gmvm::parser::parse(source)?);
        let scripts = self.scripts.clone();
        let saved = self.self_id;
        self.self_id = 0;
        let result = {
            let scope = self.take_scope();
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.vars = scope;
            let r = interp.run(&program);
            let stmt = interp.current_stmt;
            let mut scope = std::mem::replace(&mut interp.vars, gmvm::scope::Scope::new());
            self.return_scope(&mut scope);
            if r == Err(Error::DialogPending) && self.pending_dialog.is_none() {
                let list_continuation = self
                    .dialog_action_list
                    .map(|(object, list)| (object, list, self.dialog_action_cursor));
                self.pending_dialog = Some(crate::message::PendingDialog {
                    self_id: 0,
                    other_id: self.other_id,
                    event: self.current_event,
                    program: Some(std::rc::Rc::clone(&program)),
                    index: stmt,
                    object: 0,
                    list: 0,
                    action: 0,
                    is_action_list: false,
                    list_continuation,
                });
            }
            r
        };
        self.self_id = saved;
        result
    }

    /// Run a script by name with `self` bound to `id`.
    pub fn run_script(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        let body = self
            .scripts
            .get(name)
            .cloned()
            .ok_or(Error::Message("no such script"))?;
        self.run_script_body(name, body, args)
    }

    /// Run an already-resolved script body. `call` resolves the name once
    /// and hands the body straight here, instead of hashing it in
    /// `contains_key` and again in `run_script`'s `get`.
    pub(super) fn run_script_body(
        &mut self,
        name: &str,
        body: std::rc::Rc<Vec<gmvm::ast::Stmt>>,
        args: &[Value],
    ) -> Result<Value, Error> {
        let saved = self.self_id;
        let scripts = self.scripts.clone();
        let result = {
            let scope = self.take_scope();
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.vars = scope;
            let r = interp.call_script(name, &body, args);
            let mut scope = std::mem::replace(&mut interp.vars, gmvm::scope::Scope::new());
            self.return_scope(&mut scope);
            r
        };
        self.self_id = saved;
        result
    }
}

impl World {
    /// Ask the message host, honouring a deferring host: when the shell
    /// stashed the player's answer (`dialog_answer`), consume and return
    /// it without asking again (this is the re-run statement); when the
    /// host defers, publish the message and abort with `DialogPending`
    /// (the runner that started this statement records the continuation).
    /// Synchronous hosts answer directly, exactly as before.
    pub fn ask_dialog(
        &mut self,
        message: &crate::message::Message,
    ) -> Result<crate::message::Answer, Error> {
        if let Some(answer) = self.dialog_answer.take() {
            return Ok(answer);
        }
        if self.messages.defers_answers() {
            let _ = self.messages.ask(message);
            return Err(Error::DialogPending);
        }
        Ok(self.messages.ask(message))
    }

    /// Resume a suspended dialog after the shell dismissed it with
    /// `answer`. Re-runs the stored statement or action with the answer
    /// stashed. Returns `false` when no dialog is pending. A further
    /// dialog in the same continuation re-suspends.
    pub fn resume_dialog(&mut self, answer: crate::message::Answer) -> bool {
        let Some(pending) = self.pending_dialog.take() else {
            return false;
        };
        self.dialog_answer = Some(answer);
        let saved_self = std::mem::replace(&mut self.self_id, pending.self_id);
        let saved_other = std::mem::replace(&mut self.other_id, pending.other_id);
        let saved_event = std::mem::replace(&mut self.current_event, pending.event);
        if pending.is_action_list {
            let _ = crate::events::resume_actions(
                self,
                pending.object,
                pending.event,
                pending.list,
                pending.action,
            );
        } else if let Some(program) = &pending.program {
            let scripts = self.scripts.clone();
            let scope = self.take_scope();
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.vars = scope;
            let result = interp.run_from(program, pending.index);
            let stmt = interp.current_stmt;
            let mut scope = std::mem::replace(&mut interp.vars, gmvm::scope::Scope::new());
            self.return_scope(&mut scope);
            if result == Err(Error::DialogPending) && self.pending_dialog.is_none() {
                self.pending_dialog = Some(crate::message::PendingDialog {
                    self_id: pending.self_id,
                    other_id: pending.other_id,
                    event: pending.event,
                    program: pending.program.clone(),
                    index: stmt,
                    object: pending.object,
                    list: pending.list,
                    action: pending.action,
                    is_action_list: false,
                    list_continuation: pending.list_continuation,
                });
            } else if result.is_ok() {
                // The runner returns from the code action into the DnD list
                // that called it and keeps running the rest of the list. The
                // re-run only executed the GML, so finish the list here; the
                // Load button's sprite reset and the helper's kill live there.
                if let Some((object, list, action)) = pending.list_continuation {
                    let _ = crate::events::resume_actions(
                        self,
                        object,
                        pending.event,
                        list,
                        action + 1,
                    );
                }
            }
        }
        self.self_id = saved_self;
        self.other_id = saved_other;
        self.current_event = saved_event;
        true
    }

    /// Whether a dialog is suspended awaiting the player.
    pub fn dialog_pending(&self) -> bool {
        self.pending_dialog.is_some()
    }
}
