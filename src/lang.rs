//! Translate interface strings on the GUI thread. Python errors retain their original text.
use std::cell::Cell;
thread_local! { static FRENCH: Cell<bool> = const { Cell::new(false) }; }
pub fn set_french(value: bool) {
    FRENCH.set(value);
}
pub fn t(label: &str) -> &str {
    if !FRENCH.get() {
        return label;
    }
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
        _ => label,
    }
}

pub fn hint(message: &str) -> Option<&'static str> {
    let message = message.trim();
    let (en, fr) = match message.split(':').next()? {
        "IndentationError" | "TabError" => (
            "Check the spaces at the beginning of each line. Use four spaces inside a block.",
            "Vérifie les espaces au début des lignes. Utilise quatre espaces dans un bloc.",
        ),
        "SyntaxError" => (
            "Check the colon, quotes and brackets on this line and the one above.",
            "Vérifie les deux-points, les guillemets et les parenthèses sur cette ligne et la précédente.",
        ),
        "NameError" | "UnboundLocalError" => (
            "Check spelling and capitals. Give the variable a value before using it.",
            "Vérifie les majuscules et donne une valeur à la variable avant de l’utiliser.",
        ),
        "IndexError" => (
            "The first index is 0. The last is len(sequence) - 1.",
            "Le premier indice est 0. Le dernier est len(sequence) - 1.",
        ),
        "TypeError" => (
            "Check the types. input() returns text, even when you enter a number.",
            "Vérifie les types. input() renvoie du texte, même si tu tapes un nombre.",
        ),
        "ValueError" => (
            "Check the value you entered and any conversion such as int() or float().",
            "Vérifie la valeur saisie et les conversions comme int() ou float().",
        ),
        "ZeroDivisionError" => (
            "Check whether the divisor can be zero.",
            "Vérifie si le diviseur peut être zéro.",
        ),
        "FileNotFoundError" => (
            "Check the file name and the folder of your running script.",
            "Vérifie le nom du fichier et le dossier du script exécuté.",
        ),
        "AttributeError" => (
            "Check the object's type and the spelling of the attribute or method.",
            "Vérifie le type de l’objet et le nom de l’attribut ou de la méthode.",
        ),
        _ => return None,
    };
    Some(if FRENCH.get() { fr } else { en })
}

#[test]
fn language_changes_hints_and_labels() {
    set_french(true);
    assert_eq!(t("Run"), "Exécuter");
    assert!(hint("NameError: n").unwrap().contains("Vérifie"));
    set_french(false);
    assert_eq!(t("Run"), "Run");
    assert!(hint("NameError: n").unwrap().contains("Check"));
}
