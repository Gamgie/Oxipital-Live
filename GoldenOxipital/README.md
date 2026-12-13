# Golden Oxipital

Console live d'Oxipital, construite sur [Golden Core](https://github.com/Golden-Geek/GoldenCore) (le socle de MapGyver2 et
Chataigne2). Elle se connecte au composant `LiveServer` du package Unity `com.gamgie.oxipital.live` (Oxipital-Packages,
branche `GoldenOxipital`, protocole dans `Live/PROTOCOL.md`) et reproduit toute la scène Unity sous forme de nœuds Golden.

## Ce que fait la console

- **Miroir complet de la scène** : chaque objet exposé par OSCQuery côté Unity (Ballet, groupes d'orbes, de forces, de
  lumières, caméras, etc.) devient un dossier, chaque champ public un paramètre (float, int, bool, enum, vec2/vec3,
  couleur HDR, texte), chaque méthode publique un bouton. Les adresses sont celles d'OSCQuery/Chataigne.
- **Liaison dans les deux sens** : une modification dans la console part vers Unity ; une valeur que Unity change elle-même
  (preset, Timeline, script, valeur qui oscille, nombre de particules) revient dans la console en direct. Les nœuds gardent
  leur identité quand la scène change.
- **La console est maître au démarrage** : quand Unity (re)démarre, ou à la première connexion d'un projet Golden Oxipital
  qui connaît déjà la scène, la console renvoie ses valeurs à Unity, `count` des managers compris : les groupes manquants
  sont recréés puis reçoivent leurs valeurs à mesure qu'ils apparaissent. Seuls les champs que la console ne connaît pas
  encore prennent la valeur de Unity. Trois secondes après le dernier groupe recréé, ce que Unity n'a toujours pas est
  retiré de la console. Un projet vide (première fois) prend au contraire tout de Unity.
- **Groupes à la volée** : sur chaque manager (composant qui a un `count`), les boutons *Add* / *Remove* ajoutent ou
  retirent un groupe ; le miroir suit. Sur *Force Groups*, *Add Radial*, *Add Axial*… ajoutent une force d'un seul type
  (champ `forceType` du groupe).
- **Particle Editor** (comme l'éditeur de particules de MapGyver2) : à gauche la liste du ballet (Orbs, Forces, Lights,
  recherche), à droite la vue 3D et l'image de la caméra en incrustation. « + » ajoute un groupe d'orbes, une force
  Standard ou d'un type (Radial, Axial...) ou un groupe de lumières ; « − » retire le dernier. Cliquer une ligne l'ouvre
  dans l'Inspector et surligne ses dancers dans la vue 3D. Les forces au-delà des 4 emplacements de l'OrbVFX sont grisées
  avec ⚠. Ce panneau, Camera et Presets se rajoutent tout seuls à une disposition enregistrée qui ne les a pas.
- **Groupes comme MapGyver2** : dans la console un groupe d'orbes s'appelle *Orb 1* (Unity garde « Orb Group 1 »), ses
  dancers sont des *Members*. *Orb 1* montre la simulation (Paused, Reset, Capacity) et Bounds ; ses enfants *Pattern*
  (placement, members, taille, animation, Follow, puis les **shapes** empilées comme des modifiers : Circle, « + Shape »
  Line, Noise..., chacune avec ses options ; retirer = Amount 0), *Emitter* (Emission, Physics) et *Rendering* (Color,
  Color Over Life / Over Speed en gradients, Particles ; Metallic / Smoothness seulement en rendu Lit). *Force 1* : sa
  force + *Pattern* ; *Light 1* : sa lumière + *Pattern* + *Effects*. Libellés et infobulles sont ceux de la console
  (`groups.svelte.ts`), les adresses Unity ne changent pas. Mis de côté pour l'instant : textures, texture Spout, custom
  mesh, optical flow weight (ira dans les forces), grid. L'onglet 3D View n'est plus dans la disposition par défaut (la
  vue 3D est dans le Particle Editor).
- **Sections** : les paramètres de chaque composant sont rangés en sections repliables, une par `[Header]` du script C#.
  Une force d'un type donné n'affiche que *General Parameters* et la section de son type (toutes en *Standard*).
- **Caméra** : l'inspecteur de l'objet *Cameras* montre en haut la projection (seules les sections du mode choisi), puis le
  contrôleur (type, objectif, transition), puis uniquement les réglages du type actif (Orbital, Spaceship, Sensor = SOMI,
  Spline, Manual). *Manual* place la caméra à la main (position, rotation, lissage). Les autres objets restent sous
  *Other objects*.
- **Entrées vidéo** : les médias (images, vidéos, webcam, NDI, textures partagées) vivent dans MapGyver2, qui les envoie à
  Unity en Spout (`Oxipital_InputTexture`, `OxipitalFlow`) sur la même machine ou en NDI depuis une autre. Chaque entrée
  de la scène a un composant *Video Input* : *Source* Spout ou Ndi, et en Ndi une liste des sources NDI vues sur le
  réseau. Celle de la caméra s'affiche dans l'inspecteur de *Cameras*, celle du flux optique sur *Ballet > Optical Flow*.
- **Dégradés** : les dégradés Unity (ex. couleur sur la vie) sont des dégradés Golden éditables (8 clés au plus).
- **Courbes** : les `AnimationCurve` Unity (ex. taille sur la vie) sont des courbes Golden, avec l'éditeur de courbes de
  Golden. Les tangentes Unity deviennent des poignées de Bézier (exact, poids compris), une clé en escalier (tangente
  infinie) un segment *Hold*. Les autres easings de Golden (steps, shape, bruit...) n'existent pas dans Unity : ils
  partent en segments droits.
- **Presets** (dossier *Presets* du nœud *Oxipital Engine*) : liste des presets du moteur, chargement avec un temps
  d'interpolation, point de bascule des valeurs discrètes et courbe (smooth / linear), sauvegarde (*Save As*), suppression,
  portée `/` (scène) ou chemin d'un groupe.
- **Panneau Presets** (onglet à côté de la vue 3D) : grille des presets avec leur vignette, rangés en dossiers (fil
  d'Ariane, tuile *..* pour remonter). Clic : chargement avec le temps du dossier *Presets*. *Save* enregistre la scène
  dans le dossier ouvert, avec une vignette (capture très basse résolution de la Game view de Unity) ; 📷 refait la
  vignette ; ✕ supprime (deux clics) ; glisser une vignette sur un dossier ou sur *..* la déplace ; *+ Folder* crée un
  dossier. Les mêmes actions existent dans le dossier *Presets* du moteur (*Snapshot*, *New Folder*, *Move*).
- **Vue caméra** (onglet *Camera* à côté de la vue 3D) : ce que rend la caméra Unity (la sortie Spout, mode de projection
  compris), en petit, quelques images par seconde. Unity n'envoie les images que pendant que l'onglet est affiché.
  Réglages : *3D View > Camera Preview Rate* (images/s, 10 par défaut, 0 = coupé) et *Camera Preview Width* (480 px).
  Si l'image est à l'envers, cocher *Preview Flip* sur le Live Server dans Unity.
- **Vue 3D** (panneau *Oxipital View*) : position, intensité et taille de chaque danseur, et la caméra Unity avec son
  champ de vision, en temps réel (jusqu'à 30 images/s). Clic sur la légende ou double-clic sur un point : sélectionne le
  groupe dans l'inspecteur.
- **Reconnexion automatique** toutes les secondes si Unity est arrêté ou relancé.

## Prérequis

- Rust 1.97 ou plus récent, Node 22 ou plus récent avec **npm 11** (npm 10 plante sur l'installation des workspaces).
- Sur Windows : les outils de build C++ de Visual Studio et WebView2 (comme pour toute app Tauri).
- Le sous-module Golden Core : `git submodule update --init --recursive` (épinglé sur `34fbdf7`).

## Lancer

```sh
cd GoldenOxipital
npx -y npm@11 install           # une fois
cargo run -p GoldenOxipital      # fenêtre de bureau
cargo run -p GoldenOxipital -- --headless   # sans fenêtre : interface sur http://127.0.0.1:7010
```

Le premier build compile Golden Core (plusieurs minutes). La console peut tourner sur une autre machine que Unity
(régie sur scène, tour de rendu près du projecteur) : renseigner l'adresse dans *Connection*.

Côté Unity : ajouter le composant *Oxipital > Live Server* dans la scène (port 9020), puis lancer le Play mode.

## Utilisation

1. Dans l'outliner, *Engines > Oxipital Engine* : régler *Host* (IP de la machine Unity) et *Port* (9020).
   *Connected* et *Status* indiquent l'état du lien, *Unity* la version du moteur.
2. Le dossier *Scene* se remplit avec la scène Unity. Sélectionner un groupe pour le régler dans l'inspecteur.
3. *View > Stream Rate* règle la fréquence de la vue 3D (0 = coupée).
4. Les paramètres peuvent être placés dans les tableaux de bord Golden comme n'importe quel paramètre.

## MIDI et contrôleurs

Golden Oxipital a son propre serveur OSCQuery, port **44000** par défaut (Chataigne2 utilise 42000, MapGyver 43000), à
activer dans *Preferences > OSCQuery* (constaté désactivé au premier lancement). Chataigne peut alors piloter la console,
ou continuer à piloter Unity directement (port 8999) : les deux coexistent, et toute valeur changée par Chataigne côté
Unity remonte dans la console.

## Limites connues

- Les `Vector4` sont éditables seulement en texte JSON.
- La vue caméra est un aperçu (JPEG basse résolution, quelques images/s), pas un retour vidéo : pour l'image pleine
  qualité, le Spout / NDI de Unity.
- Vérifié contre la scène simulée d'Oxipital Live (dans le cloud) ; **pas encore vérifié** contre la vraie scène Unity
  (environ 3000 paramètres), ni la fenêtre de bureau et le build sous Windows, ni les tableaux de bord sur les paramètres
  du miroir.

## Vérifications sans Unity

Voir [tools/checks/README.md](tools/checks/README.md) : scène Unity simulée, contrôles API (valeurs, groupes, presets,
dégradés) et contrôle navigateur (interface, vue 3D, inspecteur en direct).

## Licence

GPL-3.0, comme Golden Core dont elle dépend.
