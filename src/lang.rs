//! Translate interface strings on the GUI thread. Python errors retain their original text.
use std::cell::Cell;

mod de;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Fr,
    De,
}

impl Lang {
    /// Every language with the name shown in the menus.
    pub const ALL: [(Lang, &'static str); 3] = [(Lang::En, "English"), (Lang::Fr, "Français"), (Lang::De, "Deutsch")];

    /// The code used in settings files.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
            Lang::De => "de",
        }
    }

    /// From a code or name in a settings file. `None` if empty or unknown.
    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().to_lowercase().as_str() {
            "en" | "english" => Some(Lang::En),
            "fr" | "french" | "français" | "francais" => Some(Lang::Fr),
            "de" | "german" | "deutsch" => Some(Lang::De),
            _ => None,
        }
    }
}

thread_local! { static LANG: Cell<Lang> = const { Cell::new(Lang::En) }; }
pub fn set(value: Lang) {
    LANG.set(value);
}
pub fn current() -> Lang {
    LANG.get()
}

/// The text in the current language.
pub fn pick<T>(en: T, fr: T, de: T) -> T {
    match current() {
        Lang::En => en,
        Lang::Fr => fr,
        Lang::De => de,
    }
}

/// Keep dynamic values out of the translation key. Rust checks the
/// placeholders in every language and evaluates only the selected branch.
macro_rules! tr {
    ($en:literal, $fr:literal, $de:literal $(, $arg:expr)* $(,)?) => {
        match $crate::lang::current() {
            $crate::lang::Lang::En => format!($en $(, $arg)*),
            $crate::lang::Lang::Fr => format!($fr $(, $arg)*),
            $crate::lang::Lang::De => format!($de $(, $arg)*),
        }
    };
}
pub(crate) use tr;

pub fn t(label: &str) -> &str {
    match current() {
        Lang::En => label,
        Lang::Fr => french(label),
        Lang::De => de::label(label),
    }
}

fn french(label: &str) -> &str {
    match label {
        "File" => "Fichier",
        "Edit" => "Édition",
        "View" => "Affichage",
        "Help" => "Aide",
        "New" => "Nouveau",
        "Open" => "Ouvrir",
        "Save" => "Enregistrer",
        "Save •" => "Enregistrer •",
        "Run" => "Exécuter",
        "Running" => "Exécution de",
        "── Program finished ──" => "── Programme terminé ──",
        "Stop" => "Arrêter",
        "Booklet" => "Livret",
        "Focus" => "Code seul",
        "Quit" => "Quitter",
        "New Python File…" => "Nouveau fichier Python…",
        "Open Python File…" => "Ouvrir un fichier Python…",
        "New Project…" => "Nouveau projet…",
        "Open Project…" => "Ouvrir un projet…",
        "Open Project Folder…" => "Ouvrir un dossier de projet…",
        "New File in Project…" => "Nouveau fichier dans le projet…",
        "Open Recent" => "Ouvertures récentes",
        "Clear history" => "Effacer l’historique",
        "Print…" => "Imprimer…",
        "Print" => "Imprimer",
        "Export as PDF…" => "Exporter en PDF…",
        "Export as PDF" => "Exporter en PDF",
        "Export assignment ZIP…" => "Exporter le devoir en ZIP…",
        "Python Interpreter" => "Interpréteur Python",
        "Python Interpreter…" => "Interpréteur Python…",
        "Undo" => "Annuler",
        "Redo" => "Rétablir",
        "Find and replace…" => "Rechercher et remplacer…",
        "Search booklet" => "Chercher dans le livret",
        "Dark mode" => "Mode sombre",
        "UML class diagram" => "Diagramme de classes UML",
        "UML grid" => "Grille UML",
        "Focus on code (F11)" => "Code seul (F11)",
        "School setup and diagnostics" => "Configuration et diagnostic",
        "Keyboard Shortcuts" => "Raccourcis clavier",
        "About EduPython" => "À propos d’EduPython",
        "File…" => "Fichier…",
        "Python File…" => "Fichier Python…",
        "Project…" => "Projet…",
        "Write Python, run it, and see your classes as UML." => {
            "Écris et exécute du code Python et visualise tes classes en UML."
        }
        "or drag a Python file here" => "ou dépose un fichier Python ici",
        "or drop a Python file or booklet PDF here" => "ou dépose ici un fichier Python ou un livret PDF",
        "Open booklet PDF…" => "Ouvrir un livret PDF…",
        "Drop to open this PDF as the booklet" => "Dépose ce PDF pour l’ouvrir comme livret",
        "Drop to open the Python file in a new tab" => "Dépose le fichier Python pour l’ouvrir dans un nouvel onglet",
        "Drop one booklet PDF at a time." => "Dépose un seul livret PDF à la fois.",
        "The booklet is fixed by the current configuration." => "La configuration actuelle impose le livret.",
        "Choose a readable PDF with at least one page." => "Choisis un PDF lisible d’au moins une page.",
        "Several files, classes and UML:" => "Plusieurs fichiers, classes et UML",
        "New Project" => "Nouveau projet",
        "Project name:" => "Nom du projet",
        "Location:" => "Emplacement",
        "Choose…" => "Choisir…",
        "Start with:" => "Commencer avec",
        "File name:" => "Nom du fichier",
        "Saved in:" => "Dossier",
        "New Python File" => "Nouveau fichier Python",
        "Change…" => "Modifier…",
        "Create" => "Créer",
        "Cancel" => "Annuler",
        "Close" => "Fermer",
        "Close…" => "Fermer…",
        "New File" => "Nouveau fichier",
        "Rename…" => "Renommer…",
        "Delete…" => "Supprimer…",
        "Rename File" => "Renommer le fichier",
        "Rename" => "Renommer",
        "Delete File" => "Supprimer le fichier",
        "Delete" => "Supprimer",
        "Close File" => "Fermer le fichier",
        "Save and close" => "Enregistrer et fermer",
        "Close without saving" => "Fermer sans enregistrer",
        "Unsaved changes" => "Modifications non enregistrées",
        "Do you want to save your changes first?" => "Veux-tu d’abord enregistrer tes modifications ?",
        "Don't save" => "Ne pas enregistrer",
        "Select files. Includes your current edits." => {
            "Sélectionne les fichiers. Les modifications en cours sont incluses."
        }
        "Only current file" => "Fichier actif uniquement",
        "Identified hand-in" => "Devoir nominatif",
        "Pupil ID" => "Identifiant",
        "Includes full paths and pupil ID." => "Inclut les chemins complets et ton identifiant.",
        "Includes file names and pupil ID." => "Inclut les noms de fichiers et ton identifiant.",
        "Share with file names only. No login or paths." => "Noms de fichiers uniquement, sans identifiant ni chemin.",
        "Python source only. Images, sounds and other assets are excluded." => {
            "Code Python uniquement. Les images, sons et autres fichiers sont exclus."
        }
        "Export…" => "Exporter…",
        "Clear" => "Effacer",
        "Copy" => "Copier",
        "Output shortened" => "Sortie tronquée",
        "Type input for your program here and press Enter" => "Tape ta réponse ici et appuie sur Entrée",
        "Input (available while the program runs)" => "Saisie disponible pendant l’exécution",
        "Find in code" => "Rechercher dans le code",
        "Previous" => "Précédent",
        "Next" => "Suivant",
        "Replace with" => "Remplacer par",
        "Replace" => "Remplacer",
        "Replace all" => "Tout remplacer",
        "Compare" => "Comparer",
        "Save a copy…" => "Enregistrer une copie…",
        "Reload from disk" => "Recharger depuis le disque",
        "Keep editing" => "Continuer la modification",
        "Editor" => "Éditeur",
        "On disk" => "Sur le disque",
        "Your editor contents are still here. Reload discards your edits." => {
            "Ton code est toujours ici. Recharger efface tes modifications."
        }
        "Review recovered work…" => "Examiner le travail récupéré…",
        "Recovery unavailable. Save your work regularly." => {
            "Récupération indisponible. Enregistre ton travail régulièrement."
        }
        "Later" => "Plus tard",
        "Discard draft" => "Supprimer le brouillon",
        "Confirm discard" => "Confirmer la suppression",
        "Retry" => "Réessayer",
        "Retry school setup" => "Réessayer la configuration",
        "Check again" => "Revérifier",
        "Copy report" => "Copier le rapport",
        "No Python found" => "Python introuvable",
        "preparing Python…" => "Préparation de Python…",
        "looking for Python…" => "Recherche de Python…",
        "Browse…" => "Parcourir…",
        "Use this" => "Utiliser",
        "Find automatically" => "Détection automatique",
        "Use this interpreter:" => "Utiliser cet interpréteur",
        "In use:" => "En cours d’utilisation",
        "School settings:" => "Configuration scolaire",
        "Package folders:" => "Dossiers des bibliothèques",
        "installed" => "installé",
        "not installed" => "non installé",
        "New Class" => "Nouvelle classe",
        "Class name:" => "Nom de la classe",
        "Name:" => "Nom",
        "Type:" => "Type",
        "Add class" => "Ajouter la classe",
        "Add attribute" => "Ajouter l’attribut",
        "Add method" => "Ajouter la méthode",
        "Add constructor" => "Ajouter le constructeur",
        "Delete method" => "Supprimer la méthode",
        "Set it from a constructor parameter (__init__)" => "Utiliser un paramètre du constructeur (__init__)",
        "Parameters (without self):" => "Paramètres (sans self)",
        "Return type (optional):" => "Type de retour (facultatif)",
        "Class" => "Classe",
        "Fit" => "Ajuster",
        "Arrange" => "Organiser",
        "Export SVG…" => "Exporter en SVG…",
        "No booklet yet" => "Livret indisponible",
        "Download the booklet" => "Télécharger le livret",
        "Downloading the booklet…" => "Téléchargement du livret…",
        "Choose the PDF…" => "Choisir le PDF…",
        "Drop it here" => "Dépose-le ici",
        "Drag the PDF here" => "Dépose le PDF ici",
        "Search the booklet (Ctrl+Shift+F)" => "Chercher dans le livret (Ctrl+Maj+F)",
        "Problem in" => "Erreur dans",
        "line" => "ligne",
        "Empty Python file" => "Fichier Python vide",
        "Pygame (Skeleton) – a window and the game loop" => "Pygame – fenêtre et boucle de jeu",
        "Recent files" => "Fichiers récents",
        "Recent projects" => "Projets récents",
        "Script (2CB) – cinema tickets with input, print and if" => {
            "Script (2CB) – billets de cinéma avec input, print et if"
        }
        "Classes (1CB) – a class in its own file" => "Classes (1CB) – une classe dans son propre fichier",
        "Pygame (1CB) – Pong with Paddle and Ball classes" => "Pygame (1CB) – Pong avec les classes Paddle et Ball",
        "Return to the start screen." => "Revenir à l’écran d’accueil.",
        "Try a complete example." => "Essaie un exemple complet.",
        "Run the open file" => "Exécuter le fichier ouvert",
        "Search the booklet" => "Chercher dans le livret",
        "Run the main project file" => "Exécuter le fichier principal",
        "Find and replace in code" => "Rechercher et remplacer dans le code",
        "Focus on code" => "Code seul",
        "New Python file" => "Nouveau fichier Python",
        "Open Python file" => "Ouvrir un fichier Python",
        "New / open project" => "Créer / ouvrir un projet",
        "Close file" => "Fermer le fichier",
        "Print selected files" => "Imprimer la sélection",
        "Layout" => "Disposition",
        "Automatic" => "Automatique",
        "Beginner (2CB)" => "Débutant (2CB)",
        "Advanced (1CB)" => "Avancé (1CB)",
        "Add attribute…" => "Ajouter un attribut…",
        "Add method…" => "Ajouter une méthode…",
        "Go to constructor" => "Aller au constructeur",
        "Add constructor…" => "Ajouter un constructeur…",
        "Go to class code" => "Aller au code de la classe",
        "New class…" => "Nouvelle classe…",
        "Arrange automatically" => "Organiser automatiquement",
        "Use unique parameters and leave out self." => "Choisis des paramètres distincts sans self.",
        "Examples" => "Exemples",
        "e.g. Exercise1" => "p. ex. Exercice1",
        "e.g. game.py" => "p. ex. jeu.py",
        "e.g. ex3_9.py" => "p. ex. ex3_9.py",
        "e.g. Player" => "p. ex. Joueur",
        "e.g. score" => "p. ex. score",
        "e.g. move" => "p. ex. deplacer",
        "e.g. p:(int,int), speed:float" => "p. ex. p:(int,int), vitesse:float",
        "e.g. C:\\Python313\\python.exe or /usr/bin/python3" => "p. ex. C:\\Python313\\python.exe ou /usr/bin/python3",
        "pick" => "choisir",
        "Open Python files" => "Ouvrir des fichiers Python",
        "Open a project folder" => "Ouvrir un dossier de projet",
        "Save the program as" => "Enregistrer le programme sous",
        "Where should the project be created?" => "Où créer le projet ?",
        "Where should the file be saved?" => "Où enregistrer le fichier ?",
        "Choose the Python program" => "Choisir l’interpréteur Python",
        "New Python file or project" => "Nouveau fichier Python ou projet",
        "Open a project folder or a Python file" => "Ouvrir un dossier de projet ou un fichier Python",
        "Stop the program (Shift+F5)" => "Arrêter le programme (Maj+F5)",
        "Light / dark mode" => "Mode clair ou sombre",
        "No booklet found. Click to see how to get it." => "Livret introuvable. Clique ici pour en ajouter un.",
        "Show the class diagram (left)" => "Afficher le diagramme de classes à gauche",
        "Setup required" => "Configuration requise",
        "Click to change" => "Clique pour modifier",
        "Click for details" => "Clique pour voir les détails",
        "Close (not saved yet)" => "Fermer (modifications non enregistrées)",
        "Close (Ctrl+W)" => "Fermer (Ctrl+W)",
        "Not saved yet.\n" => "Modifications non enregistrées.\n",
        "Right-click: rename, close" => "Clic droit pour renommer ou fermer",
        "Right-click: rename, close, delete" => "Clic droit pour renommer, fermer ou supprimer",
        "The running program is stopped." => "Le programme en cours sera arrêté.",
        "Click to show this line in the editor" => "Clique pour voir cette ligne dans l’éditeur",
        "Export UML diagram" => "Exporter le diagramme UML",
        "Add a new class" => "Ajouter une classe",
        "Show the whole diagram" => "Afficher tout le diagramme",
        "Arrange all boxes automatically" => "Organiser toutes les classes automatiquement",
        "Save the diagram as an image (SVG)" => "Enregistrer le diagramme au format SVG",
        "Drag boxes · double-click opens code · right-click to add members" => {
            "Déplace les classes · Double-clic pour le code · Clic droit pour ajouter un membre"
        }
        "Each parameter also becomes an attribute (self.x = x)." => {
            "Chaque paramètre devient aussi un attribut (self.x = x)."
        }
        "The booklet (Python reference, a PDF) is shown here. Add it once, EduPython keeps it." => {
            "Le livret de référence Python au format PDF s’affiche ici. EduPython en garde une copie."
        }
        "Online" => "En ligne",
        "From edupython.lu (or gashi.lu if that does not answer)" => {
            "Depuis edupython.lu ou gashi.lu si le premier site ne répond pas"
        }
        "Offline: you already have the PDF" => "Hors ligne, si tu as déjà le PDF",
        "or" => "ou",
        "EduPython keeps a copy, so it also works offline." => {
            "EduPython conserve une copie pour une utilisation hors ligne."
        }
        "For IT: install it for all users" => "Service informatique · Installation pour tous les utilisateurs",
        "Any one of these. EduPython checks them at start, so restart it afterwards." => {
            "Choisissez une méthode, puis redémarrez EduPython pour appliquer la configuration."
        }
        "(the folder of EduPython)" => "(le dossier d’EduPython)",
        "3. Or give it in the shortcut (Target field):" => "3. Indiquez le fichier dans le champ Cible du raccourci.",
        "Opening the booklet…" => "Ouverture du livret…",
        "Select whole page" => "Sélectionner toute la page",
        "Previous page (Page Up)" => "Page précédente (Page préc.)",
        "Next page (Page Down)" => "Page suivante (Page suiv.)",
        "Zoom out (Ctrl + mouse wheel, or pinch)" => "Réduire (Ctrl + molette ou pincement)",
        "Zoom in (Ctrl + mouse wheel, or pinch)" => "Agrandir (Ctrl + molette ou pincement)",
        "Fit to width" => "Ajuster à la largeur",
        "not found" => "introuvable",
        "Prev" => "Précédent",
        "Previous match (Shift+Enter)" => "Résultat précédent (Maj+Entrée)",
        "Next match (Enter)" => "Résultat suivant (Entrée)",
        "Clear search" => "Effacer la recherche",
        "Build .exe…" => "Créer un .exe…",
        "Build Program…" => "Créer un exécutable…",
        "Build .exe" => "Créer un .exe",
        "Build Program" => "Créer un exécutable",
        "Build…" => "Compiler…",
        "Keep confidential solutions out of distributed demos." => {
            "Retire les solutions confidentielles avant de distribuer une démo."
        }
        "Show a console window (for print() and input())" => "Afficher la console pour print() et input()",
        "This builds a program for this computer's system only. For a Windows .exe, build it on Windows." => {
            "Le programme fonctionnera sur ce système uniquement. Pour créer un .exe Windows, compile le programme sous Windows."
        }
        "It takes a few minutes; the first build on a computer takes longer." => {
            "La compilation prend quelques minutes. La première prend plus de temps."
        }
        "this takes several minutes" => "cela prend plusieurs minutes",
        "Install pygame-ce" => "Installer pygame-ce",
        "Version:" => "Version",
        "Python is set up by your school and cannot be changed here." => {
            "Ton école a configuré Python. Tu ne peux pas le modifier ici."
        }
        "set by your school" => "configuré par ton école",
        "bundled" => "intégré",
        "chosen by you" => "sélectionné par toi",
        "found automatically" => "détecté automatiquement",
        "A Python editor for classes 2CB (code) and 1CB (classes, UML, pygame)." => {
            "Un éditeur Python pour les classes de 2CB (programmation) et de 1CB (classes, UML et pygame)."
        }
        "On a Mac, Ctrl and ⌘ both work." => "Sur Mac, les touches Ctrl et ⌘ fonctionnent toutes les deux.",
        "New file (next to the open one)" => "Nouveau fichier dans le même dossier",
        "Zoom the code or the booklet (under the mouse)" => "Zoom sur le code ou le livret sous le pointeur",
        "Comment / uncomment lines" => "Commenter ou décommenter les lignes",
        "Indent / unindent (also several lines)" => "Augmenter ou réduire le retrait d’une ou plusieurs lignes",
        "Undo / redo" => "Annuler ou rétablir",
        "Code font size" => "Taille de la police du code",
        "Zoom whole window" => "Zoom sur toute la fenêtre",
        "Saved" => "Enregistré",
        "Print dialog opened" => "Fenêtre d’impression ouverte",
        "Copy saved. You can now reload the original or keep editing." => {
            "Copie enregistrée. Tu peux recharger l’original ou continuer à le modifier."
        }
        "No project" => "Aucun projet",
        "No folder" => "Aucun dossier",
        "Not a file." => "Ce chemin ne désigne pas un fichier.",
        "File unavailable. Reconnect the drive and open it again." => {
            "Fichier inaccessible. Reconnecte le lecteur et ouvre à nouveau le fichier."
        }
        "Please enter a file name." => "Saisis un nom de fichier.",
        "Please choose a folder." => "Choisis un dossier.",
        "Please enter a project name." => "Saisis un nom de projet.",
        "Use only letters, digits and _ (so the file can be imported)." => {
            "Utilise uniquement des lettres, des chiffres et le caractère _ pour pouvoir importer le fichier."
        }
        "File changed on disk. Save a copy or reload." => {
            "Le fichier a changé sur le disque. Enregistre une copie ou recharge le fichier."
        }
        "File changed on disk. Check the original before renaming." => {
            "Le fichier a changé sur le disque. Vérifie l’original avant de le renommer."
        }
        "File changed on disk. Check the original before deleting." => {
            "Le fichier a changé sur le disque. Vérifie l’original avant de le supprimer."
        }
        "Still preparing Python… try again in a moment." => {
            "Préparation de Python en cours. Réessaie dans un instant."
        }
        "Still looking for Python… try again in a moment." => {
            "Recherche de Python en cours. Réessaie dans un instant."
        }
        "No Python 3 interpreter was found. Install Python from python.org, or choose one in File > Python Interpreter…" => {
            "Interpréteur Python 3 introuvable. Installe Python depuis python.org ou sélectionne un interpréteur dans Fichier > Interpréteur Python…"
        }
        "No Python 3 interpreter was found. Please tell your teacher." => {
            "Interpréteur Python 3 introuvable. Préviens ton professeur."
        }
        "Choose a destination outside the source files." => "Choisis une destination différente des fichiers sources.",
        "Choose an .svg file." => "Choisis un fichier .svg.",
        "Choose a .zip file." => "Choisis un fichier .zip.",
        "Choose a .pdf file." => "Choisis un fichier .pdf.",
        "Invalid file name" => "Nom de fichier non valide",
        "Check the selected files and try again." => "Vérifie les fichiers sélectionnés et réessaie.",
        "Review the project changes first." => "Vérifie d’abord les modifications du projet.",
        "Review the file changes first." => "Vérifie d’abord les modifications du fichier.",
        "Could not find the class in the code." => "Classe introuvable dans le code.",
        "Python must be ready to check the proposed changes." => {
            "Attends que Python soit prêt pour vérifier les modifications proposées."
        }
        "The class name must be a valid Python name (letters, digits, _)." => {
            "Choisis un nom de classe valide en Python (lettres, chiffres et _)."
        }
        "The name must be a valid Python name (letters, digits, _)." => {
            "Choisis un nom valide en Python (lettres, chiffres et _)."
        }
        "The method name must be a valid Python name." => "Choisis un nom de méthode valide en Python.",
        "Input busy. Please try again." => "La saisie est occupée. Réessaie dans un instant.",
        "Checking Python again…" => "Nouvelle vérification de Python…",
        "Stopped\n" => "Programme arrêté\n",
        "── Building the program failed (see the messages above) ──" => {
            "── Échec de la compilation. Consulte les messages ci-dessus. ──"
        }
        "── Build stopped ──" => "── Compilation arrêtée ──",
        "Tip: pygame is not installed. Click the Python version in the toolbar to install it.\n" => {
            "pygame n’est pas installé. Clique sur la version de Python dans la barre d’outils pour l’installer.\n"
        }
        "This takes a few minutes. The first time, Nuitka may also download a C compiler (about 150 MB).\n" => {
            "Cela prend quelques minutes. La première fois, Nuitka peut télécharger un compilateur C (environ 150 Mo).\n"
        }
        "Files the program opens itself (images, sounds, .txt) must be next to it, as they were next to the .py file.\n" => {
            "Place les fichiers utilisés par le programme (images, sons, .txt) dans le même dossier que l’exécutable.\n"
        }
        "Printing must start from the main window." => "Lance l’impression à partir de la fenêtre principale.",
        "Could not prepare the pages." => "Impossible de préparer les pages.",
        "Could not start printing." => "Impossible de lancer l’impression.",
        "Check failed" => "Échec de la vérification",
        "Unavailable" => "Indisponible",
        "School" => "École",
        "Home" => "Domicile",
        "Import failed" => "Échec de l’importation",
        "Python unavailable or still preparing" => "Python indisponible ou en cours de préparation",
        "Booklet unavailable" => "Livret indisponible",
        "Booklet changed · check edition" => "Livret modifié · vérifie l’édition",
        " · SHA-256 verified" => " · SHA-256 vérifié",
        "Projects folder · writable" => "Dossier des projets · écriture autorisée",
        "Projects folder unavailable or read-only" => "Dossier des projets indisponible ou en lecture seule",
        "Bigger code font (Ctrl+Alt +)" => "Agrandir le texte du code (Ctrl+Alt +)",
        "Smaller code font (Ctrl+Alt −)" => "Réduire le texte du code (Ctrl+Alt −)",
        "The PDF has no pages." => "Le PDF ne contient aucune page.",
        "Settings unavailable. You can still edit and save. Check the school connection and retry, or ask your teacher." => {
            "Configuration indisponible. Tu peux toujours modifier et enregistrer ton travail. Vérifie la connexion à l’école et réessaie ou demande à ton professeur."
        }
        "The requested booklet is unavailable. Reconnect and retry." => {
            "Le livret demandé est indisponible. Reconnecte-toi et réessaie."
        }
        "The booklet does not match the edition approved by your school. Please tell your teacher." => {
            "Le livret ne correspond pas à l’édition approuvée par ton école. Préviens ton professeur."
        }
        "The exam booklet is unavailable. Please tell your teacher." => {
            "Le livret d’examen est indisponible. Préviens ton professeur."
        }
        "The configured booklet is unavailable. Reconnect and retry." => {
            "Le livret configuré est indisponible. Reconnecte-toi et réessaie."
        }
        "Unknown school profile. Check the school settings." => {
            "Profil scolaire inconnu. Vérifie la configuration de l’école."
        }
        "Could not download it. Is the computer online?" => {
            "Échec du téléchargement. L’ordinateur est-il connecté à Internet ?"
        }
        "No app-data folder" => "Dossier de données de l’application introuvable",
        "No file name" => "Nom de fichier manquant",
        "The bundled interpreter is missing." => "L’interpréteur intégré est introuvable.",
        "Ctrl + mouse wheel / pinch" => "Ctrl + molette / pincement",
        "Shift+F5" => "Maj+F5",
        "Ctrl+Shift+O" => "Ctrl+Maj+O",
        "Ctrl+Shift+N / Ctrl+O" => "Ctrl+Maj+N / Ctrl+O",
        "Ctrl+Shift+F" => "Ctrl+Maj+F",
        "Tab / Shift+Tab" => "Tab / Maj+Tab",
        "Ctrl+Z / Ctrl+Shift+Z" => "Ctrl+Z / Ctrl+Maj+Z",
        "Yes" => "Oui",
        "No" => "Non",
        "New file (Ctrl+T)" => "Nouveau fichier (Ctrl+T)",
        "Tip for 1CB: put each class in its own file, e.g. ball.py for class Ball." => {
            "Conseil pour la 1CB : place chaque classe dans son propre fichier, par exemple ball.py pour la classe Ball."
        }
        "Remember to update import lines in other files." => {
            "Pense à mettre à jour les importations dans les autres fichiers."
        }
        "PDF saved." => "PDF enregistré.",
        "No classes yet.\nRight-click here (or press + Class) to add one,\nor write  class Name:  in your code." => {
            "Aucune classe.\nClic droit ou bouton + Classe pour en ajouter une,\nou écris  class Nom:  dans ton code."
        }
        "Syntax check unavailable" => "Vérification de la syntaxe indisponible",
        "Unreachable code" => "Code inaccessible",
        "Console" => "Console",
        "Language" => "Langue",
        "e.g. player.py" => "p. ex. joueur.py",
        "Exercises" => "Exercices",
        "SVG image" => "Image SVG",
        "No printer was chosen." => "Aucune imprimante sélectionnée.",
        "The printer did not accept the document." => "L’imprimante a refusé le document.",
        "Printing stopped." => "Impression interrompue.",
        "EduPython crashed" => "EduPython a planté",
        "Sorry, EduPython hit an error and has to close." => "Désolé, EduPython a rencontré une erreur et doit se fermer.",
        "Press Enter to close this window..." => "Appuie sur Entrée pour fermer cette fenêtre...",
        _ => label,
    }
}

pub fn unreachable_hint(reason: &crate::python::ExitReason) -> &'static str {
    use crate::python::ExitReason::*;
    let (en, fr, de) = match reason {
        Return => (
            "The function ends at return. This statement will never run.",
            "La fonction se termine avec return. Cette instruction ne sera jamais exécutée.",
            "Die Funktion endet bei return. Diese Anweisung wird nie ausgeführt.",
        ),
        Break => (
            "break exits the loop before this statement can run.",
            "break quitte la boucle avant que cette instruction puisse être exécutée.",
            "break verlässt die Schleife, bevor diese Anweisung ausgeführt werden kann.",
        ),
        Continue => (
            "continue skips the rest of this iteration of the loop.",
            "continue passe à l’itération suivante sans exécuter la suite du bloc.",
            "continue überspringt den Rest dieses Schleifendurchlaufs.",
        ),
        Raise => (
            "raise triggers an exception, so Python skips the rest of this block.",
            "raise déclenche une exception. Python saute la suite de ce bloc.",
            "raise löst eine Ausnahme aus. Python überspringt den Rest dieses Blocks.",
        ),
        Branches => (
            "Every branch of this condition leaves this block, so this statement will never run.",
            "Chaque branche de cette condition quitte ce bloc. Cette instruction ne sera jamais exécutée.",
            "Jeder Zweig dieser Bedingung verlässt den Block. Diese Anweisung wird nie ausgeführt.",
        ),
    };
    pick(en, fr, de)
}

pub fn hint(message: &str) -> Option<&'static str> {
    let message = message.trim();
    let (en, fr, de) = match message.split(':').next()? {
        "IndentationError" if message.contains("expected an indented block") => (
            "Place the cursor before the first word of the line after the colon and press Tab to indent it.",
            "Place le curseur avant le premier mot de la ligne qui suit les deux-points et appuie sur Tab pour la décaler vers la droite.",
            "Setze den Cursor vor das erste Wort der Zeile nach dem Doppelpunkt und drücke Tab, um sie einzurücken.",
        ),
        "IndentationError" if message.contains("unexpected indent") => (
            "Press Shift+Tab on this line to move it one level to the left.",
            "Appuie sur Maj+Tab sur cette ligne pour la décaler d’un niveau vers la gauche.",
            "Drücke in dieser Zeile Umschalt+Tab, um sie eine Stufe nach links zu rücken.",
        ),
        "IndentationError" => (
            "Align this line with the others in the same block. Use Tab to indent and Shift+Tab to move back.",
            "Aligne cette ligne avec les autres lignes du même bloc. Utilise Tab pour aller vers la droite et Maj+Tab pour revenir vers la gauche.",
            "Richte diese Zeile an den anderen Zeilen im selben Block aus. Tab rückt ein, Umschalt+Tab rückt aus.",
        ),
        "TabError" => (
            "Remove the indentation on the affected lines, then use Tab in EduPython to indent them again.",
            "Supprime le retrait des lignes concernées, puis utilise Tab dans EduPython pour les indenter à nouveau.",
            "Entferne die Einrückung der betroffenen Zeilen und rücke sie dann mit Tab in EduPython neu ein.",
        ),
        // The parser marks where it got stuck. Preserve any more precise
        // diagnosis it supplied without adding a speculative second hint.
        "SyntaxError" if message == "SyntaxError: invalid syntax" => (
            "The marker shows where Python got stuck. Read the statement from the beginning. The mistake may be before the marker.",
            "Le repère indique où Python a bloqué. Relis l’instruction depuis le début. L’erreur peut se trouver avant le repère.",
            "Die Markierung zeigt, wo Python nicht weiterkam. Lies die Anweisung von Anfang an. Der Fehler kann vor der Markierung liegen.",
        ),
        "NameError" | "UnboundLocalError" => (
            "Check spelling and capitals. Give the variable a value before using it.",
            "Vérifie les majuscules et donne une valeur à la variable avant de l’utiliser.",
            "Prüfe Schreibweise und Großbuchstaben. Gib der Variable einen Wert, bevor du sie verwendest.",
        ),
        "IndexError" => (
            "The first index is 0. The last is len(sequence) - 1.",
            "Le premier indice est 0. Le dernier est len(sequence) - 1.",
            "Der erste Index ist 0. Der letzte ist len(sequence) - 1.",
        ),
        "TypeError" => (
            "Check the types. input() returns text, even when you enter a number.",
            "Vérifie les types. input() renvoie du texte, même si tu tapes un nombre.",
            "Prüfe die Typen. input() liefert Text, auch wenn du eine Zahl eingibst.",
        ),
        "ValueError" => (
            "Check the value you entered and any conversion such as int() or float().",
            "Vérifie la valeur saisie et les conversions comme int() ou float().",
            "Prüfe den eingegebenen Wert und Umwandlungen wie int() oder float().",
        ),
        "ZeroDivisionError" => (
            "Check whether the divisor can be zero.",
            "Vérifie si le diviseur peut être zéro.",
            "Prüfe, ob der Divisor null sein kann.",
        ),
        "FileNotFoundError" => (
            "Check the file name and the folder of your running script.",
            "Vérifie le nom du fichier et le dossier du script exécuté.",
            "Prüfe den Dateinamen und den Ordner des laufenden Programms.",
        ),
        "AttributeError" => (
            "Check the object's type and the spelling of the attribute or method.",
            "Vérifie le type de l’objet et le nom de l’attribut ou de la méthode.",
            "Prüfe den Typ des Objekts und die Schreibweise des Attributs oder der Methode.",
        ),
        "ModuleNotFoundError" | "ImportError" => (
            "Check the module name and the Python interpreter you selected.",
            "Vérifie le nom du module et l’interpréteur Python sélectionné.",
            "Prüfe den Namen des Moduls und den ausgewählten Python-Interpreter.",
        ),
        "KeyError" => (
            "Check that this key exists in the dictionary.",
            "Vérifie que cette clé existe dans le dictionnaire.",
            "Prüfe, ob dieser Schlüssel im Dictionary vorhanden ist.",
        ),
        "RecursionError" => (
            "Check when your function stops calling itself.",
            "Vérifie la condition qui arrête les appels récursifs.",
            "Prüfe, wann deine Funktion aufhört, sich selbst aufzurufen.",
        ),
        _ => return None,
    };
    Some(pick(en, fr, de))
}

#[test]
fn only_generic_syntax_errors_need_a_reading_hint() {
    for (lang, _) in Lang::ALL {
        set(lang);
        let advice = hint("SyntaxError: invalid syntax\n").unwrap();
        assert!(advice.contains(pick("before the marker", "avant le repère", "vor der Markierung")));
        for detail in [
            "expected ':'",
            "invalid syntax. Perhaps you forgot a comma?",
            "invalid syntax. Maybe you meant '==' or ':=' instead of '='?",
            "'return' outside function",
            "'(' was never closed",
            "a future parser diagnostic",
        ] {
            let message = format!("SyntaxError: {detail}");
            assert_eq!(hint(&message), None);
            if lang == Lang::En || detail == "a future parser diagnostic" {
                assert_eq!(python_message(&message), message);
            }
        }
    }
    set(Lang::En);
}

#[test]
fn indentation_hints_follow_the_editor_keys() {
    for (lang, back) in [(Lang::En, "Shift+Tab"), (Lang::Fr, "Maj+Tab"), (Lang::De, "Umschalt+Tab")] {
        set(lang);
        let missing = hint("IndentationError: expected an indented block after 'if' statement on line 1").unwrap();
        assert!(missing.contains("Tab") && !missing.contains(back));
        assert!(hint("IndentationError: unexpected indent").unwrap().contains(back));
        assert!(hint("IndentationError: unindent does not match any outer indentation level").unwrap().contains(back));
        assert!(hint("TabError: inconsistent use of tabs and spaces in indentation").unwrap().contains("Tab"));
    }
    set(Lang::En);
}

#[test]
fn language_changes_hints_and_labels() {
    set(Lang::Fr);
    assert_eq!(t("Run"), "Exécuter");
    assert!(hint("NameError: n").unwrap().contains("Vérifie"));
    set(Lang::En);
    assert_eq!(t("Run"), "Run");
    assert!(hint("NameError: n").unwrap().contains("Check"));
}

/// Only translate known Python diagnostics. Keep user code, exception names,
/// paths and custom exception text intact for copying and troubleshooting.
pub fn python_message(message: &str) -> std::borrow::Cow<'_, str> {
    use std::borrow::Cow;
    let lang = current();
    if lang == Lang::En {
        return Cow::Borrowed(message);
    }
    if message == "Traceback (most recent call last):" {
        return Cow::Borrowed(pick(message, "Trace des appels (appel le plus récent en dernier)", "Aufrufverlauf (letzter Aufruf zuletzt)"));
    }
    if let Some((path, rest)) = message
        .strip_prefix("  File \"")
        .and_then(|line| line.split_once("\", line "))
    {
        return Cow::Owned(if lang == Lang::De {
            format!("  Datei „{path}“, Zeile {rest}")
        } else {
            format!("  Fichier « {path} », ligne {}", rest.replacen(", in ", ", dans ", 1))
        });
    }
    let Some((kind, detail)) = message.split_once(": ") else {
        return Cow::Borrowed(message);
    };
    if lang == Lang::De {
        return de::diagnostic(kind, detail).map_or(Cow::Borrowed(message), |de| Cow::Owned(format!("{kind}: {de}")));
    }
    let fr = match (kind, detail) {
        ("SyntaxError", "invalid syntax") => "Syntaxe incorrecte".into(),
        ("SyntaxError", "invalid syntax. Perhaps you forgot a comma?") => {
            "Syntaxe incorrecte. As-tu oublié une virgule ?".into()
        }
        ("SyntaxError", "invalid syntax. Maybe you meant '==' or ':=' instead of '='?") => {
            "Syntaxe incorrecte. Voulais-tu écrire « == » ou « := » à la place de « = » ?".into()
        }
        ("SyntaxError", "expected ':'") => "Il manque le signe « : »".into(),
        ("SyntaxError", s) if s.starts_with("unterminated string literal") => {
            "Chaîne de caractères non terminée".into()
        }
        ("SyntaxError", s) if s.ends_with(" was never closed") => {
            format!("{} n’a pas été fermé", s.trim_end_matches(" was never closed"))
        }
        ("IndentationError", s) if s.starts_with("expected an indented block") => {
            "Un bloc en retrait est attendu".into()
        }
        ("IndentationError", "unexpected indent") => "Retrait inattendu".into(),
        ("IndentationError", "unindent does not match any outer indentation level") => {
            "Retrait différent de celui des blocs précédents".into()
        }
        ("TabError", "inconsistent use of tabs and spaces in indentation") => {
            "Le retrait mélange des tabulations et des espaces".into()
        }
        ("NameError", s) if s.starts_with("name ") && s[5..].contains(" is not defined") => {
            let (name, rest) = s[5..].split_once(" is not defined").unwrap();
            format!(
                "Le nom {name} n’est pas défini{}",
                rest.replace("Did you mean:", "Voulais-tu écrire")
            )
        }
        ("UnboundLocalError", s) if s.starts_with("cannot access local variable '") => {
            format!(
                "La variable locale « {} » n’a pas encore de valeur",
                s.split('\'').nth(1).unwrap_or_default()
            )
        }
        ("ZeroDivisionError", "division by zero" | "float division by zero" | "complex division by zero") => {
            "Division par zéro".into()
        }
        ("ZeroDivisionError", "integer division or modulo by zero" | "integer modulo by zero" | "float modulo") => {
            "Division entière ou modulo par zéro".into()
        }
        ("IndexError", "list index out of range") => "Indice en dehors des limites de la liste".into(),
        ("IndexError", "string index out of range") => "Indice en dehors des limites de la chaîne".into(),
        ("IndexError", "tuple index out of range") => "Indice en dehors des limites du tuple".into(),
        ("KeyError", key) => format!("Clé introuvable dans le dictionnaire, {key}"),
        ("ModuleNotFoundError", s) if s.starts_with("No module named ") => {
            format!("Module introuvable, {}", s.trim_start_matches("No module named "))
        }
        ("ValueError", s) if s.starts_with("invalid literal for int() with base 10: ") => format!(
            "Impossible de convertir {} en entier",
            s.trim_start_matches("invalid literal for int() with base 10: ")
        ),
        ("ValueError", s) if s.starts_with("could not convert string to float: ") => format!(
            "Impossible de convertir {} en nombre décimal",
            s.trim_start_matches("could not convert string to float: ")
        ),
        ("ValueError", "math domain error") => "Valeur hors du domaine de la fonction mathématique".into(),
        ("TypeError", s) if s.starts_with("unsupported operand type(s) for ") => {
            format!(
                "Types incompatibles pour l’opération {}",
                s.trim_start_matches("unsupported operand type(s) for ")
                    .replacen(" and ", " et ", 1)
            )
        }
        ("TypeError", s) if s.ends_with(" object is not callable") => format!(
            "Un objet de type {} ne peut pas être appelé comme une fonction",
            s.trim_end_matches(" object is not callable")
        ),
        ("TypeError", s) if s.ends_with(" object is not subscriptable") => format!(
            "Un objet de type {} ne permet pas l’accès par indice",
            s.trim_end_matches(" object is not subscriptable")
        ),
        ("TypeError", s) if s.starts_with("can only concatenate str ") => {
            "Seules deux chaînes de caractères peuvent être concaténées".into()
        }
        ("FileNotFoundError", s) if s.starts_with("[Errno 2] No such file or directory: ") => format!(
            "Fichier ou dossier introuvable, {}",
            s.trim_start_matches("[Errno 2] No such file or directory: ")
        ),
        ("AttributeError", s) if s.contains(" has no attribute ") => s
            .replacen(" object has no attribute ", " n’a pas d’attribut ", 1)
            .replacen(" has no attribute ", " n’a pas d’attribut ", 1)
            .replace("Did you mean:", "Voulais-tu écrire"),
        ("RecursionError", s) if s.starts_with("maximum recursion depth exceeded") => {
            "Profondeur maximale de récursion dépassée".into()
        }
        ("EOFError", "EOF when reading a line") => "Fin de la saisie avant la lecture d’une ligne".into(),
        _ => return Cow::Borrowed(message),
    };
    Cow::Owned(format!("{kind}: {fr}"))
}

#[test]
fn french_dialogs_and_errors_preserve_identifiers_and_code() {
    set(Lang::Fr);
    assert_eq!(t("About EduPython"), "À propos d’EduPython");
    assert_eq!(t("Undo / redo"), "Annuler ou rétablir");
    assert_eq!(
        crate::project::python_file_name("").unwrap_err(),
        "Saisis un nom de fichier."
    );
    assert!(
        crate::project::python_file_name("pygame")
            .unwrap_err()
            .contains("pygame.py masquerait")
    );
    assert_eq!(
        python_message("ZeroDivisionError: division by zero"),
        "ZeroDivisionError: Division par zéro"
    );
    assert_eq!(
        python_message("NameError: name 'âge' is not defined"),
        "NameError: Le nom 'âge' n’est pas défini"
    );
    assert_eq!(
        python_message("ModuleNotFoundError: No module named 'maths'"),
        "ModuleNotFoundError: Module introuvable, 'maths'"
    );
    assert_eq!(
        python_message("ValueError: my custom error"),
        "ValueError: my custom error"
    );
    set(Lang::En);
    assert_eq!(
        python_message("ZeroDivisionError: division by zero"),
        "ZeroDivisionError: division by zero"
    );
}

#[test]
fn german_covers_every_french_label() {
    let keys = |source: &'static str| -> Vec<&'static str> {
        source.lines()
            .filter_map(|l| l.strip_prefix("        \"").and_then(|l| l.split_once("\" =>")).map(|(key, _)| key))
            .filter(|key| !key.contains("\" "))
            .collect()
    };
    let french_table = include_str!("lang.rs").split_once("fn french(").unwrap().1.split_once("\n}").unwrap().0;
    let german_table = include_str!("lang/de.rs").split_once("\n}").unwrap().0;
    let (fr, de) = (keys(french_table), keys(german_table));
    assert!(fr.len() > 300);
    assert_eq!(fr, de);
}

#[test]
fn german_labels_hints_and_diagnostics() {
    set(Lang::De);
    assert_eq!(t("Run"), "Ausführen");
    assert_eq!(t("not a label"), "not a label");
    for (en, de) in [
        ("ZeroDivisionError: division by zero", "ZeroDivisionError: Division durch null"),
        ("NameError: name 'âge' is not defined", "NameError: Der Name 'âge' ist nicht definiert"),
        ("NameError: name 'pint' is not defined. Did you mean: 'print'?", "NameError: Der Name 'pint' ist nicht definiert. Meintest du 'print'?"),
        ("SyntaxError: '(' was never closed", "SyntaxError: '(' wurde nicht geschlossen"),
        ("AttributeError: 'Ball' object has no attribute 'x'", "AttributeError: 'Ball' hat kein Attribut 'x'"),
        ("  File \"a.py\", line 3, in f", "  Datei „a.py“, Zeile 3, in f"),
        ("ValueError: my custom error", "ValueError: my custom error"),
        ("SyntaxError: 'return' outside function", "SyntaxError: 'return' outside function"),
    ] {
        assert_eq!(python_message(en), de);
    }
    assert!(hint("KeyError: 'a'").unwrap().contains("Schlüssel"));
    set(Lang::En);
}

#[test]
fn language_codes_and_names() {
    for (lang, name) in Lang::ALL {
        assert_eq!((Lang::parse(lang.code()), Lang::parse(name)), (Some(lang), Some(lang)));
    }
    assert_eq!(Lang::parse(" FR "), Some(Lang::Fr));
    assert_eq!((Lang::parse(""), Lang::parse("xx"), Lang::default()), (None, None, Lang::En));
}
