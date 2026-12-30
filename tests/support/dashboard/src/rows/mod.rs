//! Rows of each tab. Every one comes from a record the repository or the
//! runtime published. Nothing here reads files or starts work.
pub mod art;
pub mod faults;
pub mod launches;
pub mod services;
use crate::{
    sources::{Row, Visual, agent, ago, presence},
    state::{Grouping, State},
    theme::*,
};
use aether_admin::{
    board::{Board, Stage as Phase, Task},
    catalog::{App, Outcome, Verdict},
    format,
    gates::{self, Gate, State as Hold, Step},
    history::{self, History},
    meter::Live,
    runs::Run,
    sessions::{self, Regime, Session, State as Life},
    timeline,
};
use ratatui::style::Color;

/// Prefix of group keys outside the test tree, kept when a batch is replaced.
pub const CLOSED: char = '§';

fn arrow(closed: bool) -> &'static str {
    if closed { "▸" } else { "▾" }
}
fn heading(key: String, depth: usize, name: &str, closed: bool, state: String) -> Row {
    Row {
        group: true,
        key,
        ..Row::new(
            format!("{}{} {name}", "  ".repeat(depth), arrow(closed)),
            &state,
            format!("{name}\n{state}"),
        )
    }
}

pub fn life(s: &Session) -> &'static str {
    match s.state {
        Life::Ended if s.failure.is_some() => "falhou",
        Life::Live => "ativa",
        Life::Closing => "encerrando",
        Life::Ended => "encerrada",
        Life::Interrupted => "interrompida",
    }
}
fn title(s: &Session) -> String {
    if s.package.is_empty() && s.app() != "Opening app" {
        "Preparação".into()
    } else if s.package.is_empty() {
        "Abrindo app".into()
    } else {
        s.app()
    }
}
pub fn name(s: &Session) -> String {
    format!("{} · {}", title(s), s.short())
}
pub fn hold(state: Hold) -> &'static str {
    match state {
        Hold::NotObserved => "não observado",
        Hold::Dormant => "sem pedidos",
        Hold::Preparing => "preparando",
        Hold::Acquired => "adquirido",
        Hold::Retained => "retido",
        Hold::Draining => "drenando",
        Hold::Released => "liberado",
        Hold::Unknown => "sem liberação",
    }
}
pub fn verdict(v: Verdict) -> &'static str {
    match v {
        Verdict::NotTested => "não testado",
        Verdict::Inspected => "APK inspecionado",
        Verdict::Installs => "instala",
        Verdict::Boots => "abre",
        Verdict::Partial => "parcial",
        Verdict::Functional => "demo funcional",
        Verdict::Failed => "falhou",
        Verdict::Blocked => "bloqueado",
    }
}
pub fn phase(p: Phase) -> &'static str {
    match p {
        Phase::Active => "Em andamento",
        Phase::Blocked => "Bloqueada",
        Phase::Next => "Planejada",
        Phase::Later => "Condicional",
        Phase::Done => "Concluída",
    }
}

/// Sessions, each with its gates and its processes.
pub fn runtime(s: &State) -> Vec<Row> {
    let filtering = s.filter != 0 || !s.query.is_empty();
    let shut = |k: &str| !filtering && s.closed.contains(k);
    let mut rows: Vec<Row> = s.sessions.unread().map(unread).collect();
    for x in &s.sessions.items {
        let key = format!("{CLOSED}s:{}", x.id);
        let closed = shut(&key);
        let live = s.meter.usage.get(&x.id);
        rows.push(session(s, x, live, &key, closed));
        if closed {
            continue;
        }
        let tree = gates::tree(x);
        let seen: Vec<_> = tree
            .iter()
            .filter(|g| g.state != Hold::NotObserved)
            .collect();
        let held = seen.iter().filter(|g| g.state != Hold::Released).count();
        let key = format!("{CLOSED}g:{}", x.id);
        let closed = shut(&key);
        let state = if held > 0 {
            format!("{held} de {} em uso", seen.len())
        } else {
            format!("{} liberados", seen.len())
        };
        let mut group = heading(key, 1, "Gates QGK", closed, state);
        group.detail = "Ciclo IN · Await · Couple · Execute · OUT · Free\nDerivado dos eventos da sessão. Um passo sem evento fica em branco.".into();
        rows.push(group);
        if !closed {
            rows.extend(seen.into_iter().map(|g| gate(g, x)));
        }
        let key = format!("{CLOSED}w:{}", x.id);
        let closed = shut(&key);
        let running = x.running().count();
        let state = if x.is_live() {
            format!("{running} de {} ativos", x.workers.len())
        } else {
            format!("{} encerrados", x.workers.len())
        };
        rows.push(heading(key, 1, "Processos", closed, state));
        if !closed {
            rows.extend(processes(x, live));
        }
        if let Some(all) = s.art.get(&x.id) {
            rows.extend(art::rows(x, all, &shut));
        }
        if let Some(all) = s.services.get(&x.id) {
            rows.extend(services::rows(x, all, &shut));
        }
    }
    rows
}
/// A run whose journal cannot be read, or not yet. Only what the host shows.
fn unread(r: &Run) -> Row {
    let mut detail = format!(
        "{}\n\nPID  {}\nRegime pedido  {}\nIniciado  {}\nProcessos  {}\n",
        if r.private {
            "Iniciado com --no-evidence. A sessão é privada: nem o app nem o diário aparecem aqui."
        } else {
            "O diário ainda não tem o primeiro evento."
        },
        r.pid,
        r.regime.title(),
        ago(r.at),
        r.processes.len(),
    );
    for p in &r.processes {
        detail += &format!("{}  PID {}\n", p.name, p.pid);
    }
    Row {
        key: format!("{CLOSED}r:{}", r.pid),
        tags: vec!["ATIVAS"],
        ..Row::new(
            if r.private {
                format!("● Sessão privada · {}", r.regime.title())
            } else {
                format!("● Abrindo {} · {}", r.title(), r.regime.title())
            },
            "ativa",
            detail,
        )
    }
}
fn session(s: &State, x: &Session, live: Option<&Live>, key: &str, closed: bool) -> Row {
    let frames = s.frames.get(&x.id);
    let stages = timeline::stages(x, frames.and_then(|f| f.first_frame_ms));
    let mut detail = format!(
        "Sessão  {}\nPacote  {}\nRegime  {}\n",
        x.id,
        dash(&x.package),
        x.regime.map_or("não registrado", Regime::title)
    );
    if let Some(why) = &x.failure {
        detail += &format!(
            "× {}\n",
            if why == sessions::COLLECTED {
                "O Core recolheu a sessão depois da falha de um worker ou de uma verificação."
            } else {
                why
            }
        );
    }
    detail += &format!(
        "Origem  {}\nDuração  {}\n",
        if x.origin.is_empty() {
            "comando aether run"
        } else {
            &x.origin
        },
        format::seconds(x.elapsed() / 1000.)
    );
    match live.filter(|l| !l.processes.is_empty()) {
        Some(l) => {
            detail += &format!(
                "CPU agora  {}\nMemória agora  {}\nThreads  {}\nDescritores  {}\nDisco  {}/s\n",
                l.now().map_or("—".into(), |c| format!("{c:.0}%")),
                format::bytes(l.footprint()),
                l.threads(),
                l.descriptors(),
                format::bytes(l.io as u64)
            )
        }
        None => match x.totals() {
            // This regime publishes no worker samples. That is not zero.
            None => detail += "CPU e memória  não amostradas neste regime (AET-165)\n",
            Some(total) => {
                detail += &format!(
                    "CPU acumulada  {}\nMemória somada  {}\nChamadas Mach  {}\nChamadas Unix  {}\n",
                    format::millis(total.cpu_ms),
                    format::bytes(total.footprint),
                    count(total.mach_calls),
                    count(total.unix_calls)
                )
            }
        },
    }
    if !stages.is_empty() {
        let framed = stages.iter().any(|s| s.name == "First frame");
        detail += &format!(
            "{}  {}\n",
            if framed {
                "Até o 1º quadro"
            } else {
                "Último marco"
            },
            format::millis(timeline::total(&stages))
        );
    }
    if let Some(f) = frames.filter(|f| !f.times.is_empty()) {
        detail += &format!(
            "Apresentações  {}\nDescartes  {}\n",
            f.times.len(),
            f.dropped
        );
    }
    if x.state == Life::Interrupted {
        detail += "⚠ O diário termina antes da retirada\n";
    }
    if x.is_live() {
        detail +=
            "\nEncerre pela janela do app. Ainda não há contrato para parar de fora (AET-164).";
    }
    Row {
        group: true,
        key: key.into(),
        file: x.path.join("activation.jsonl"),
        samples: live.map_or(vec![], |l| l.cpu.iter().map(|c| f64::from(*c)).collect()),
        unit: "%",
        tags: vec![if x.is_live() { "ATIVAS" } else { "ENCERRADAS" }],
        visual: if stages.is_empty() {
            Visual::None
        } else {
            Visual::Stages(stages)
        },
        app: if x.origin.is_empty() {
            x.package.clone()
        } else {
            String::new()
        },
        ..Row::new(
            format!(
                "{} {}{}",
                arrow(closed),
                name(x),
                x.regime
                    .map_or(String::new(), |r| format!(" · {}", r.title()))
            ),
            life(x),
            detail,
        )
    }
}
/// Names the shared model keeps in English.
pub fn stage(name: &str) -> &str {
    match name {
        "Plan and Binder domain" => "Plano e domínio Binder",
        "Core services" => "Serviços centrais",
        "ART and package scan" => "ART e pacotes",
        "Package binding" => "Vínculo do pacote",
        "Services to storage" => "Até o armazenamento",
        "Storage ready" => "Armazenamento",
        "Activity manager idle" => "Activity manager",
        "User unlock" => "Desbloqueio",
        "Admission" => "Admissão",
        "Display authority" => "Autoridade de tela",
        "Application and presenter" => "App e apresentador",
        "First frame" => "Primeiro quadro",
        other => other,
    }
}
fn scenario(name: &str) -> &str {
    match name {
        "Install and verify signature" => "Instalação e assinatura",
        "First frame" => "Primeiro quadro",
        "Pixels match the Android reference" => "Pixels iguais ao Android de referência",
        "Resources released on close" => "Recursos liberados ao fechar",
        "Close before the first receipt" => "Fechar antes do primeiro recibo",
        "Two instances side by side" => "Duas instâncias",
        "Recovery after a lost instance" => "Recuperação após perder a instância",
        "Keyboard and symbols" => "Teclado e símbolos",
        "Two apps side by side" => "Dois apps",
        "Persistence after restart" => "Persistência após reinício",
        "Rotation" => "Rotação",
        other => other,
    }
}
fn scope(name: &str) -> &str {
    match name {
        "per environment" => "por ambiente",
        "per session" => "por sessão",
        "per app" => "por app",
        "per window" => "por janela",
        "per consumer" => "por consumidor",
        other => other,
    }
}
fn limit(a: &App) -> &'static str {
    if a.pending {
        "Instalado e preservado. O perfil atual ainda não o admite (AET-062)."
    } else if a.limitation.starts_with("The installation") {
        "A instalação não terminou. Instale de novo."
    } else if a.limitation.starts_with("Admitted") {
        "Admitido pelo perfil atual. Nenhum cenário do plano de testes o comprova ainda."
    } else if a.own {
        "Áudio só em saída lógica. Persistência e rotação ainda sem caso."
    } else if !a.inspected {
        "Ausente da imagem Android fixada."
    } else if a.limitation.contains("16 MiB") {
        "Maior que os 16 MiB aceitos pelo perfil atual. Código de terceiros também espera a AET-062."
    } else {
        "Código de terceiros só entra depois do isolamento provado na AET-062."
    }
}
/// `1 427 286`
fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ')
        }
        out.push(c)
    }
    out
}
fn gate(g: &Gate, x: &Session) -> Row {
    let d = g.definition;
    let show = |v: Option<f64>| v.map_or("—".into(), format::millis);
    let mut detail = format!(
        "{}\n\nProvedor  {}\nEscopo  {}\nConsumidor  {}\nProcesso  {}\nAtivações  {}\nPreparo  {}\nEm posse  {}\nRetenção após OUT  {}\n",
        why(g, x),
        d.provider,
        scope(d.scope),
        title(x),
        g.pid.map_or("—".into(), |p| p.to_string()),
        g.activations,
        show(g.preparation()),
        show(g.held(x.elapsed())),
        show(g.retention()),
    );
    if let Some(s) = &g.last {
        detail += &format!(
            "Última amostra  {} · {} threads · CPU {}\n",
            format::bytes(s.footprint),
            s.threads,
            format::millis(s.cpu_ms)
        );
    }
    detail += "\nEventos\n";
    for m in &g.marks {
        detail += &format!(
            "{:>9}  {:7}  {}\n",
            format::millis(m.ms),
            m.step.name(),
            m.event
        );
    }
    Row {
        key: format!("{CLOSED}{}:{}", x.id, d.id),
        file: x.path.join("activation.jsonl"),
        tags: vec![if g.state == Hold::Released {
            "LIBERADOS"
        } else {
            "EM USO"
        }],
        visual: Visual::Life(Step::ALL.map(|s| g.at(s))),
        ..Row::new(
            format!("{}{}", "  ".repeat(2 + g.depth()), d.id),
            hold(g.state),
            detail,
        )
    }
}
/// Why the capability is, or is not, still there. Recorded facts only.
fn why(g: &Gate, x: &Session) -> String {
    let closed = x.at("visual.preview.closed");
    match g.state {
        Hold::NotObserved => "Nenhum evento desta sessão cita o gate.".into(),
        Hold::Dormant => "O serviço informou que ainda não recebeu pedidos.".into(),
        Hold::Preparing => "Pedido feito. A prontidão ainda não foi confirmada.".into(),
        Hold::Acquired => format!(
            "{} continua na sessão, e esta capacidade pertence a ela.",
            title(x)
        ),
        Hold::Retained => format!(
            "A janela fechou em {}. O provedor continua ativo.",
            format::millis(closed.unwrap_or(0.))
        ),
        Hold::Draining => "Liberação pedida. O provedor ainda não foi recolhido.".into(),
        Hold::Unknown => {
            "O diário termina sem liberação. Sessão interrompida ou registro parcial.".into()
        }
        Hold::Released => {
            let free = g.at(Step::Free).unwrap_or(0.);
            match closed.filter(|c| *c < free) {
                Some(c) => format!(
                    "Liberado {} depois que a janela fechou.",
                    format::millis(free - c)
                ),
                None => format!("Liberado em {}.", format::millis(free)),
            }
        }
    }
}
fn processes(x: &Session, live: Option<&Live>) -> Vec<Row> {
    let live = live.map_or(&[][..], |l| &l.processes);
    // Memory and threads exist only when something sampled the process.
    type Sampled = Option<(u64, u32)>;
    let mut list: Vec<(String, i32, Sampled, String)> = live
        .iter()
        .map(|p| {
            let detail = format!(
                "PID  {}\nCPU agora  {}\nMemória  {}\nResidente  {}\nThreads  {}\nDescritores  {}\nDespertares  {}\nDisco lido  {}\nDisco escrito  {}\n",
                p.pid,
                p.cpu.map_or("—".into(), |c| format!("{c:.1}%")),
                format::bytes(p.usage.footprint),
                format::bytes(p.usage.resident),
                p.usage.threads,
                p.descriptors,
                p.usage.idle_wakeups + p.usage.interrupt_wakeups,
                format::bytes(p.usage.disk_read),
                format::bytes(p.usage.disk_write),
            );
            let size = Some((p.usage.footprint, p.usage.threads));
            (p.name.clone(), p.pid, size, detail)
        })
        .collect();
    if list.is_empty() {
        list = x
            .workers
            .iter()
            .map(|w| {
                let mut detail = format!(
                    "PID  {}\nInício  {}\nFim  {}\nCódigo de saída  {}\n",
                    w.pid,
                    format::millis(w.started),
                    w.ended.map_or("sem registro".into(), format::millis),
                    w.code.map_or("—".into(), |c| c.to_string()),
                );
                detail += &match &w.last {
                    Some(s) => format!(
                        "CPU acumulada  {}\nMemória na última amostra  {}\nThreads  {}\nChamadas Mach  {}\nChamadas Unix  {}\nTrocas de contexto  {}\nDisco lido  {}\nDisco escrito  {}\n",
                        format::millis(s.cpu_ms),
                        format::bytes(s.footprint),
                        s.threads,
                        count(s.mach_calls),
                        count(s.unix_calls),
                        count(s.switches),
                        format::bytes(s.disk_read),
                        format::bytes(s.disk_write),
                    ),
                    None => "Amostras  nenhuma neste regime (AET-165)\n".into(),
                };
                let size = w.last.as_ref().map(|s| (s.footprint, s.threads));
                (w.name.clone(), w.pid, size, detail)
            })
            .collect();
        list.sort_by_key(|p| std::cmp::Reverse(p.2));
    }
    let top = list
        .iter()
        .filter_map(|p| Some(p.2?.0))
        .max()
        .unwrap_or(1)
        .max(1) as f64;
    list.into_iter()
        .map(|(name, pid, size, detail)| Row {
            key: format!("{CLOSED}{}:{pid}", x.id),
            file: x.path.join(format!("{name}.stderr")),
            visual: size.map_or(Visual::None, |(memory, _)| {
                Visual::Bars(vec![(
                    "memória".into(),
                    memory as f64 / top,
                    format::bytes(memory),
                    CYAN,
                )])
            }),
            ..Row::new(
                format!("    {name}"),
                size.map_or("sem amostra".into(), |(memory, threads)| {
                    format!("{} · {threads} thr", format::bytes(memory))
                }),
                detail,
            )
        })
        .collect()
}
fn dash(s: &str) -> &str {
    if s.is_empty() { "—" } else { s }
}

pub fn apps(s: &State) -> Vec<Row> {
    let filtering = s.filter != 0 || !s.query.is_empty();
    let mut rows = vec![];
    if s.unlisted {
        rows.push(Row::new(
            "⚠ A CLI deste checkout não lista aplicativos",
            "só arquivos",
            "O estado de instalação abaixo vem apenas dos arquivos e pode estar incompleto.\nAbrir e instalar podem ser recusados.\nUma CLI compilada sem a feature keystore tem esse limite.",
        ));
    }
    for (own, name, key) in [
        (true, "Fixtures próprias", format!("{CLOSED}a:own")),
        (false, "Catálogo externo", format!("{CLOSED}a:ext")),
    ] {
        let list: Vec<_> = s.catalog.iter().filter(|a| a.own == own).collect();
        if list.is_empty() {
            continue;
        }
        let closed = !filtering && s.closed.contains(&key);
        let installed = list.iter().filter(|a| a.installation.is_some()).count();
        let waiting = list.iter().filter(|a| a.pending).count();
        let state = match (own, waiting) {
            (true, _) => format!("{installed} de {} instaladas", list.len()),
            (_, 0) => format!("{installed} de {} instalados", list.len()),
            (_, n) => format!("{installed} instalados · {n} pendentes"),
        };
        rows.push(heading(key, 0, name, closed, state));
        if !closed {
            rows.extend(list.into_iter().map(|a| app(s, a)));
        }
    }
    rows
}
fn app(s: &State, a: &App) -> Row {
    let mut detail = format!(
        "{}\n\nVersão  {}\nOrigem  {}\nABI  {}\nSDK  {}\n",
        a.package,
        dash(&a.version),
        if a.own {
            "fixture do Aether"
        } else {
            dash(&a.source)
        },
        if a.abi == "DEX only" {
            "só DEX"
        } else {
            dash(&a.abi)
        },
        dash(&a.sdk)
    );
    let last = a.last(&s.sessions.items);
    detail += &format!(
        "Instalação  {}\nÚltima sessão  {}\n",
        match &a.installation {
            Some(i) => ago(i.at),
            None if a.pending => "instalada, admissão pendente".into(),
            None => "não instalada".into(),
        },
        last.map_or("—".into(), |x| format!(
            "{} · {}",
            life(x),
            ago(x.started)
        )),
    );
    detail += &format!("⚠ {}\n", limit(a));
    if !a.scenarios.is_empty() {
        detail += "\nCenários provados no host\n";
    }
    for c in &a.scenarios {
        detail += &format!(
            "{} {}{}\n",
            match c.outcome {
                Outcome::Passed => "✓",
                Outcome::Failed => "×",
                Outcome::Pending => "○",
            },
            scenario(c.name),
            if c.case.is_empty() {
                " · sem caso no executor".into()
            } else {
                format!(" · {}", c.case)
            }
        );
    }
    if !a.permissions.is_empty() {
        detail += &format!("\nPermissões pedidas\n{}\n", a.permissions.join("\n"));
    }
    if a.installation.is_some() {
        detail += "\nTecla x abre numa janela própria";
    }
    let stem = a.package.rsplit('.').next().unwrap_or("");
    let case = format!("v6-{stem}");
    let mut row = Row {
        tags: vec![
            if a.own { "PRÓPRIOS" } else { "EXTERNOS" },
            if a.installation.is_some() {
                "INSTALADOS"
            } else if a.pending {
                "PENDENTES"
            } else {
                "SEM INSTALAÇÃO"
            },
        ],
        visual: if a.scenarios.is_empty() {
            Visual::None
        } else {
            Visual::Progress(a.passed(), a.scenarios.len())
        },
        app: a
            .installation
            .as_ref()
            .map_or(String::new(), |_| a.package.clone()),
        ..Row::new(
            format!(
                "  {}{}",
                a.name,
                if last.is_some_and(Session::is_live) {
                    "  ●"
                } else {
                    ""
                }
            ),
            verdict(a.verdict),
            detail,
        )
    };
    // Own fixtures keep the executor case that shows them on screen.
    if a.own
        && let Some(runs) = s.history.get(&case).filter(|r| !r.is_empty())
    {
        row.file = std::path::Path::new(crate::journal::ROOT)
            .join(&runs[0].0)
            .join(format!("{case}.log"));
        row.image = crate::journal::field(&runs[0].1["summary"], "session");
        row.samples = runs
            .iter()
            .rev()
            .filter_map(|(_, v)| v["summary"]["first_observed_s"].as_f64())
            .collect();
        row.unit = "s";
        row.key = case;
    } else if !a.own {
        row.file = "tasks/evidencias/118/matrix.md".into();
    }
    row
}

/// One row per task, before grouping.
pub fn tasks(board: &Board) -> Vec<Row> {
    board.tasks.iter().map(|t| task(board, t)).collect()
}
fn task(board: &Board, t: &Task) -> Row {
    let mut detail = format!(
        "{}  {}\n",
        dash(&t.milestone),
        crate::journal::clean(&t.state)
    );
    if !t.group.is_empty() || !t.priority.is_empty() {
        detail += &format!(
            "Frente  {}\nPrioridade  {}\n",
            dash(&t.group),
            dash(&t.priority)
        );
    }
    let open = board.open_dependencies(t);
    let next = board.unblocks(&t.id);
    if !open.is_empty() {
        detail += &format!("⚠ Espera  {}\n", open.join(", "));
    }
    if !next.is_empty() {
        detail += &format!("Destrava  {}\n", next.join(", "));
    }
    detail += &format!("\nDependências / bloqueios\n{}", dash(&t.notes));
    Row {
        key: t.id.clone(),
        file: t.file.clone(),
        tags: vec![phase(t.stage)],
        ..Row::new(format!("{}  {}", t.id, t.title), phase(t.stage), detail)
    }
}
pub fn grouped_tasks(s: &State, list: Vec<Row>) -> Vec<Row> {
    if s.board.tasks.is_empty() || s.grouping() == Grouping::List || !s.query.is_empty() {
        return list;
    }
    let groups: Vec<(String, String, Vec<Row>)> = if s.grouping() == Grouping::State {
        [
            Phase::Active,
            Phase::Blocked,
            Phase::Next,
            Phase::Later,
            Phase::Done,
        ]
        .map(|p| {
            let own = list.iter().filter(|r| r.tags.contains(&phase(p)));
            (phase(p).into(), phase(p).into(), own.cloned().collect())
        })
        .into()
    } else {
        s.board
            .milestones
            .iter()
            .map(|m| {
                let own = list.iter().filter(|r| m.tasks.contains(&r.key));
                let mark = if m.current { "  ◆ atual" } else { "" };
                (
                    m.code.clone(),
                    format!("{}  {}{mark}", m.code, m.title),
                    own.cloned().collect(),
                )
            })
            .collect()
    };
    let mut rows = vec![];
    for (code, name, own) in groups.into_iter().filter(|g| !g.2.is_empty()) {
        let key = format!("{CLOSED}t:{code}");
        let closed = s.filter == 0 && s.closed.contains(&key);
        let done = own
            .iter()
            .filter(|r| r.tags.contains(&phase(Phase::Done)))
            .count();
        let mut row = heading(key, 0, &name, closed, format!("{done}/{}", own.len()));
        row.visual = Visual::Progress(done, own.len());
        row.detail = own
            .iter()
            .map(|r| {
                let mark = if r.tags.contains(&phase(Phase::Done)) {
                    "✓"
                } else {
                    "○"
                };
                format!("{mark} {}", r.title)
            })
            .collect::<Vec<_>>()
            .join("\n");
        rows.push(row);
        if !closed {
            rows.extend(own.into_iter().map(|mut r| {
                r.title = format!("  {}", r.title);
                r
            }));
        }
    }
    rows
}

/// Batches of the executor, each compared with the one before it.
pub fn batches(names: &[String], h: &History) -> Vec<Row> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut row = Row {
                key: name.clone(),
                ..Row::new(
                    format!("{}  {}", history::suite(name), history::short(name)),
                    "↵",
                    format!("{name}\nEnter  anexar ao lote"),
                )
            };
            let Some(b) = h.batches.iter().find(|b| &b.name == name && b.total > 0) else {
                return row;
            };
            let (good, bad) = (b.get("APPROVED"), b.get("FAILED"));
            row.title += &format!("  {}", ago(b.started));
            row.state = if bad > 0 {
                format!("× {bad} de {}", b.total)
            } else {
                format!("✓ {good}/{}", b.total)
            };
            row.visual = Visual::Progress(good, b.total);
            let (_, month, day, clock) = format::local(b.started);
            row.detail = format!(
                "{name}\n\nAprovados  {good}\nFalhas  {bad}\nBloqueados  {}\nIniciado  {day:02}/{month:02} às {clock}\nEnter  anexar ao lote\n",
                b.get("BLOCKED"),
            );
            if let Some(before) = names
                .get(i + 1..)
                .into_iter()
                .flatten()
                .find(|n| history::suite(n) == history::suite(name))
            {
                let changes = history::compare(h, before, name);
                row.detail += &format!(
                    "\nAnte {} · {} casos em comum\n",
                    history::short(before),
                    changes.len()
                );
                for c in changes.iter().take(12) {
                    let moved = c.before.status != c.after.status;
                    row.detail += &format!(
                        "{} {}  {}{:+.2} s\n",
                        match c.after.status.as_str() {
                            "APPROVED" => "✓",
                            "FAILED" => "×",
                            _ => "○",
                        },
                        c.case,
                        if moved {
                            format!("era {} · ", c.before.status)
                        } else {
                            String::new()
                        },
                        c.after.seconds - c.before.seconds
                    );
                }
            }
            row
        })
        .collect()
}

/// Lines only. `record` adds the rest to the one under the cursor.
pub fn records(s: &State) -> Vec<Row> {
    use aether_admin::records::Severity::*;
    s.records
        .iter()
        .enumerate()
        .map(|(i, r)| Row {
            key: i.to_string(),
            title: format!("{:<12}  {:14} {}", r.time, r.scope, r.text),
            state: match r.severity {
                Info | Pass => "INFO",
                Warn => "WARN",
                Fail => "ERROR",
            }
            .into(),
            tags: vec![r.source.name()],
            ..Row::default()
        })
        .collect()
}
pub fn record(s: &State, mut row: Row) -> Row {
    let Some(r) = row.key.parse().ok().and_then(|i: usize| s.records.get(i)) else {
        return row;
    };
    row.detail = format!("{}\n\nHora  {}\n", r.text, r.time);
    for (label, value) in [
        ("Origem", r.source.name()),
        ("Escopo", &r.scope),
        ("Tag", &r.tag),
        ("PID", &r.pid),
        ("TID", &r.tid),
        ("App", &r.app),
        ("Sessão", r.session.as_deref().unwrap_or("")),
        ("Lote", r.batch.as_deref().unwrap_or("")),
        ("Gate", r.gate().unwrap_or("")),
    ] {
        if !value.is_empty() {
            row.detail += &format!("{label}  {value}\n");
        }
    }
    row.detail += &format!("Linha  {}\n", r.number);
    row.file = r.file.clone();
    row
}

pub fn overview(s: &State) -> Vec<Row> {
    let mut items = vec![Row {
        visual: Visual::Progress(s.settled(), s.run.cases.len()),
        ..Row::new(
            format!(
                "{}  ·  {}",
                if s.run.name.is_empty() {
                    "Nenhum lote"
                } else {
                    &s.run.name
                },
                format::seconds(s.run.displayed_elapsed())
            ),
            s.run.status(),
            format!(
                "{}\n{}\nEventos inválidos  {}",
                s.meta, s.host, s.run.tail.invalid
            ),
        )
    }];
    let current = s.board.current();
    let (done, total) = current.map_or((0, 0), |m| s.board.progress(m));
    items.push(Row {
        visual: Visual::Progress(done, total),
        ..Row::new(
            format!(
                "{} · tarefas no quadro",
                current.map_or("Marco", |m| &m.code)
            ),
            format!("{done}/{total}"),
            current
                .into_iter()
                .flat_map(|m| &m.tasks)
                .filter_map(|id| s.board.task(id))
                .map(|t| {
                    format!(
                        "{} {}  {}",
                        if t.stage == Phase::Done { "✓" } else { "○" },
                        t.id,
                        t.title
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
    });
    for x in s.sessions.live() {
        let mut row = session(s, x, s.meter.usage.get(&x.id), "", false);
        row.group = false;
        row.title = format!("● {}", name(x));
        items.push(row);
    }
    for (id, t) in s.recent.iter().take(4) {
        let Some(task) = s.board.task(id) else {
            continue;
        };
        items.push(Row {
            key: id.clone(),
            file: task.file.clone(),
            visual: Visual::Progress(t.done, t.total()),
            ..Row::new(
                format!("{id}  {}", task.title),
                format!("{}/{}", t.done, t.total()),
                format!(
                    "{}\n\nConcluídas  {}\nParciais  {}\nAbertas  {}\n\nCitada nos últimos commits. A aba 5 mostra as subtarefas.",
                    phase(task.stage),
                    t.done,
                    t.partial,
                    t.pending
                ),
            )
        });
    }
    // What an agent said days ago is not news. Tasks keeps it.
    let day = crate::sources::now().saturating_sub(86_400);
    let recent = |v: &&serde_json::Value| v["at"].as_u64().unwrap_or(0) >= day;
    for v in s.latest().into_iter().filter(recent).take(4) {
        let field = |k| crate::journal::field(v, k);
        let what = [field("message"), field("stage"), field("event")]
            .into_iter()
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        items.push(Row::new(
            format!("{}  {what}", field("task")),
            presence(v),
            agent(v),
        ))
    }
    let mut slow = s.run.cases.iter().collect::<Vec<_>>();
    slow.sort_by(|a, b| {
        (b["status"] == "RUNNING")
            .cmp(&(a["status"] == "RUNNING"))
            .then_with(|| (b["status"] == "FAILED").cmp(&(a["status"] == "FAILED")))
            .then_with(|| crate::state::seconds(b).total_cmp(&crate::state::seconds(a)))
    });
    for v in slow.into_iter().take(8) {
        let mut r = s.case(v);
        r.title = format!(
            "  {:>8}  {}",
            format::seconds(s.case_seconds(v)),
            crate::journal::field(v, "contract")
        );
        items.push(r)
    }
    let ended = s.sessions.items.iter().filter(|x| !x.is_live());
    for x in ended.take(8) {
        let mut row = session(s, x, None, "", false);
        row.group = false;
        row.title = format!("  {:>8}  {}", format::seconds(x.duration / 1000.), name(x));
        items.push(row);
    }
    items
}

/// Batches, public sessions and commits, newest first.
pub fn activity(s: &State) -> Vec<(u64, Color, String)> {
    let mut all = vec![];
    for b in s.past.batches.iter().filter(|b| b.total > 0).take(12) {
        let bad = b.get("FAILED");
        let label = format!("{} {}", history::suite(&b.name), b.short());
        all.push(if bad > 0 {
            (
                b.started,
                RED,
                format!("{label} · {bad} de {} falharam", b.total),
            )
        } else {
            (
                b.started,
                GREEN,
                format!("{label} · {} aprovados", b.get("APPROVED")),
            )
        });
    }
    let public = s.sessions.items.iter().filter(|x| x.origin.is_empty());
    for x in public.take(8) {
        all.push((
            x.started,
            status(life(x)),
            format!(
                "{} · {} · {}",
                name(x),
                life(x),
                format::seconds(x.elapsed() / 1000.)
            ),
        ));
    }
    for c in &s.commits {
        all.push((c.at, PURPLE, format!("{} {}", c.hash, c.subject)));
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    all
}
