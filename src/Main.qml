// The whole user interface: stock Qt Quick Controls (Fusion style, dark palette) over the `backend` object (`app.rs`).
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts

ApplicationWindow {
    id: win
    required property var backend

    width: 1100
    height: 760
    visible: true
    title: "mpdgrid"
    color: "#0a0a0b"
    font.pixelSize: 14
    palette {
        window: "#0a0a0b"
        windowText: "#e4e4e7"
        base: "#18181b"
        text: "#e4e4e7"
        button: "#18181b"
        buttonText: "#e4e4e7"
        highlight: "#2d2d32"
        highlightedText: "#e4e4e7"
        placeholderText: "#8b8b94"
        light: "#232327"
        midlight: "#232327"
        mid: "#2a2a2f"
        dark: "#111113"
    }

    readonly property color weak: "#8b8b94"
    readonly property var keys: backend.setup.keys
    // Copies, so reading one item does not convert the whole list again.
    readonly property var albums: backend.albums
    readonly property var queue: backend.queue
    readonly property var status: backend.status
    readonly property var current: status.playing >= 0 && status.playing < queue.length ? queue[status.playing] : null

    // The layout: one page or two, which one the keys act on, and whether that is shown.
    property bool single: backend.setup.single
    property real zoom: backend.setup.zoom
    property int focusPage: 0 // 0: albums, 1: now playing
    readonly property bool twoPages: current !== null // without a song there are only the albums
    readonly property int page: twoPages ? focusPage : 0
    property bool active: true

    property point pointer // where the pointer last was, to tell it moving from the panes moving under it

    // The options pane: the album folder or song file it is for ("" = closed), and its step.
    property string options: ""
    property string stage: "menu" // "menu", "playlists" or "name"

    // The search field and the sort list of each page: "", "search" or "sort".
    property var modes: ["", ""]
    readonly property string mode: modes[page]

    // The albums' order.
    property string sort: "a"
    property bool flipped: false
    property int seed: 0

    onSingleChanged: backend.save(single, zoom)
    onZoomChanged: backend.save(single, zoom)
    // Now playing's highlight starts on the playing song when it gets the focus.
    onPageChanged: {
        if (page === 1 && songSearch.text === "")
            songs.currentIndex = status.playing;
        refocus();
    }
    onOptionsChanged: refocus()

    function fmtTime(s) {
        return Math.floor(s / 60) + ":" + String(Math.floor(s % 60)).padStart(2, "0");
    }
    function cover(path, size) {
        // Ask again when a thumbnail has been written or the library has arrived.
        backend.coversReady;
        albums;
        return backend.cover(path, size);
    }

    // The keyboard is with the open search field, else with the window.
    function refocus() {
        const field = page === 0 ? albumSearch : songSearch;
        if (options !== "" && stage === "name")
            playlistName.forceActiveFocus();
        else if (options === "" && modes[page] === "search") // not `mode`: it may not have caught up with `page` yet
            field.forceActiveFocus();
        else
            stage_.forceActiveFocus();
    }
    function setMode(p, m) {
        const next = modes.slice();
        next[p] = m;
        modes = next;
        if (m !== "search")
            (p === 0 ? albumSearch : songSearch).clear();
        refocus();
    }
    function setStage(s) {
        stage = s;
        if (s !== "name")
            playlistName.clear();
        refocus();
    }

    // The focus follows the pointer: moving it over a page gives that page the keys.
    function follow(p, at) {
        if (at.x === pointer.x && at.y === pointer.y)
            return;
        pointer = at;
        if (options === "" && (twoPages || p === 0)) {
            focusPage = p;
            active = true;
        }
    }

    // A move: left and right step by one, up and down by a row, never past the ends.
    function move(dx, dy) {
        const view = page === 0 ? grid : songs;
        const columns = page === 0 ? grid.columns : 1;
        view.currentIndex = Math.max(0, Math.min(view.count - 1, view.currentIndex + dx + dy * columns));
    }
    // The highlighted album folder or song file of the focused page.
    function highlighted() {
        if (page === 0)
            return grid.currentIndex >= 0 && grid.count > 0 ? albums[grid.model[grid.currentIndex]].dir : "";
        return songs.currentIndex >= 0 && songs.count > 0 ? queue[songs.model[songs.currentIndex]].file : "";
    }
    // Enter: play the highlighted item; a search closes.
    function play() {
        const view = page === 0 ? grid : songs;
        if (view.count === 0 || view.currentIndex < 0)
            return;
        if (page === 0)
            backend.playAlbum(highlighted());
        else
            backend.playPos(songs.model[songs.currentIndex]);
        if (mode === "search")
            setMode(page, "");
    }
    // The options of the highlighted item, or of the playing one when nothing is highlighted.
    function openOptions() {
        let path = active ? highlighted() : "";
        if (!active && current)
            path = page === 0 ? current.dir : current.file;
        if (path !== "") {
            stage = "menu";
            options = path;
        }
    }
    function pickSort(p, letter) {
        if (p === 1) {
            if (backend.reorder(letter))
                setMode(1, "");
            return;
        }
        if (letter === "f") {
            flipped = !flipped;
        } else if ("atynr".includes(letter)) {
            sort = letter;
            seed = Math.floor(Math.random() * 2147483647); // a new shuffle each time
        } else {
            return;
        }
        setMode(0, "");
    }
    function runOption(action, name) {
        if (action === "queue")
            backend.enqueue(options);
        else
            backend.addToPlaylist(name, options);
        options = "";
        setStage("menu");
    }

    // A key while the options are open; false lets the playlist name field have it.
    function optionsKey(event) {
        const t = event.text.toLowerCase();
        const back = event.key === Qt.Key_Escape || (stage !== "name" && t === keys.options);
        if (stage === "menu") {
            if (back)
                options = "";
            else if (t === "a")
                setStage("playlists");
            else if (t === "q")
                runOption("queue", "");
            else if (t === "n")
                setStage("name");
        } else if (back) {
            setStage("menu");
        } else if (stage === "playlists") {
            const name = backend.playlists[parseInt(t) - 1];
            if (name !== undefined)
                runOption("add", name);
        } else {
            return false;
        }
        return true;
    }
    // Every key press comes here; returns whether it was ours.
    function handleKey(event) {
        const t = event.text;
        if (options !== "")
            return optionsKey(event);
        const prompting = mode !== "", takesText = mode === "search";
        const arrows = {
            [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1], [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0]
        };
        const letters = {[keys.up]: [0, -1], [keys.down]: [0, 1], [keys.left]: [-1, 0], [keys.right]: [1, 0]};
        const step = arrows[event.key] || (prompting ? undefined : letters[t]);
        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
        if (step || enter) {
            // A move key brings the focus back first; Enter then only does that. The sort list takes letters only.
            const wasActive = active;
            active = true;
            if ((!enter || wasActive) && !(prompting && !takesText)) {
                if (enter)
                    play();
                else
                    move(step[0], step[1]);
            }
        } else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab) {
            // With the focus off, Tab only brings it back where it was.
            if (twoPages && active)
                focusPage = 1 - focusPage;
            active = true;
        } else if (!prompting && t === keys.view) {
            single = !single;
        } else if (!prompting && t === keys.help) {
            help.open();
        } else if ((!prompting || takesText) && t === keys.options) {
            openOptions();
        } else if (event.key === Qt.Key_Space && !takesText) {
            backend.toggle();
        } else if (event.key === Qt.Key_Escape) {
            if (prompting)
                setMode(page, "");
            else
                active = false;
        } else if (!prompting && (t === keys.search || t === keys.sort)) {
            active = true;
            setMode(page, t === keys.search ? "search" : "sort");
        } else if (mode === "sort" && t.length === 1) {
            pickSort(page, t.toLowerCase());
        } else {
            return false;
        }
        return true;
    }

    Shortcut {
        sequences: [StandardKey.ZoomIn, "Ctrl+="]
        onActivated: win.zoom = Math.min(4, Math.round(win.zoom * 10 + 1) / 10)
    }
    Shortcut {
        sequences: [StandardKey.ZoomOut]
        onActivated: win.zoom = Math.max(0.5, Math.round(win.zoom * 10 - 1) / 10)
    }

    // A keycap and a name: the sort list and the options.
    component Tile: Button {
        id: tile
        required property string key
        property bool bold: false
        flat: true
        focusPolicy: Qt.NoFocus
        contentItem: Row {
            spacing: 8
            Label {
                text: tile.key.toUpperCase()
                font.bold: true
                width: Math.max(22, implicitWidth + 10)
                horizontalAlignment: Text.AlignHCenter
                background: Rectangle {
                    color: "transparent"
                    border.color: "#70707a"
                }
            }
            Label {
                text: tile.text
                font.bold: tile.bold
            }
        }
    }

    // The title and subtitle right under a cover.
    component Heading: ColumnLayout {
        id: heading
        property real size
        property string title
        property string subtitle
        spacing: 2
        Label {
            Layout.fillWidth: true
            Layout.topMargin: heading.size * 0.5
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            text: heading.title
            font.bold: true
            font.pixelSize: heading.size * 1.2
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            text: heading.subtitle
            color: "#8b8b94"
            font.pixelSize: heading.size * 0.85
        }
    }

    // A cover with a column beside it (wide) or under it (tall), shared by Now playing and the options.
    component CoverPage: Item {
        id: coverPage
        property url art
        property real npScale: 1
        readonly property bool wide: width > height
        readonly property real side: wide ? Math.min(height, width * 0.5) : Math.min(width, height * 0.55)
        // The text grows with the column's width, from the body size to at most one and a half times it.
        readonly property real textSize: (14 + (Math.max(14, Math.min(28, column.width / 30)) - 14) * 0.5) * npScale
        default property alias content: column.data

        Image {
            x: coverPage.wide ? 0 : (coverPage.width - coverPage.side) / 2
            width: coverPage.side
            height: coverPage.side
            source: coverPage.art
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            mipmap: true
        }
        ColumnLayout {
            id: column
            x: coverPage.wide ? coverPage.side + 6 : 0
            y: coverPage.wide ? 0 : coverPage.side
            width: coverPage.width - x
            height: coverPage.height - y
        }
    }

    // Everything is scaled together, for Ctrl +/-.
    Item {
        id: stage_
        width: win.width / win.zoom
        height: win.height / win.zoom
        scale: win.zoom
        transformOrigin: Item.TopLeft
        focus: true
        Keys.onPressed: event => event.accepted = win.handleKey(event)

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            // Side by side in a wide window, Now playing on top in a tall one.
            GridLayout {
                id: pages
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.margins: 8
                Layout.bottomMargin: win.twoPages ? 0 : 8
                columns: width > height ? 2 : 1
                columnSpacing: 16
                rowSpacing: 16
                uniformCellWidths: true
                uniformCellHeights: true

                // Now playing, or the options in its place.
                Item {
                    visible: win.options !== "" || (win.twoPages && (!win.single || win.page === 1))
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 1

                    HoverHandler {
                        onPointChanged: if (hovered) win.follow(1, point.scenePosition)
                    }

                    CoverPage {
                        id: nowPlaying
                        anchors.fill: parent
                        visible: win.options === ""
                        npScale: win.backend.setup.npScale
                        art: win.current ? win.cover(win.current.file, 1024) : ""
                        // The songs are much bigger when the pane is wide: the column is tall and has room.
                        readonly property real songSize: textSize * 0.92 * (wide ? 1.25 : 1)

                        Heading {
                            size: nowPlaying.textSize
                            title: win.current?.album ?? ""
                            subtitle: win.current?.artist ?? ""
                            Layout.bottomMargin: nowPlaying.textSize
                        }
                        TextField {
                            id: songSearch
                            visible: win.modes[1] === "search"
                            Layout.fillWidth: true
                            placeholderText: "Search songs"
                            Keys.onPressed: event => event.accepted = win.handleKey(event)
                        }
                        Label {
                            visible: win.modes[1] === "sort"
                            text: "Sort by:"
                        }
                        RowLayout {
                            visible: win.modes[1] === "sort"
                            Layout.alignment: Qt.AlignHCenter
                            Repeater {
                                model: [["n", "Number"], ["r", "Random"], ["f", "Flip"]]
                                Tile {
                                    required property var modelData
                                    key: modelData[0]
                                    text: modelData[1]
                                    onClicked: win.pickSort(1, key)
                                }
                            }
                        }
                        ListView {
                            id: songs
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            highlightMoveDuration: 0
                            highlightMoveVelocity: -1
                            ScrollBar.vertical: ScrollBar {}
                            palette.base: win.color // only the playing row is filled
                            model: (win.queue, win.backend.matches(songSearch.text))
                            delegate: ItemDelegate {
                                id: row
                                required property int modelData
                                required property int index
                                readonly property var song: win.queue[modelData]
                                readonly property bool cursor: ListView.isCurrentItem && win.active && win.page === 1 && win.mode !== "sort"
                                width: ListView.view.width
                                height: nowPlaying.songSize * 2
                                highlighted: modelData === win.status.playing
                                focusPolicy: Qt.NoFocus
                                font.pixelSize: nowPlaying.songSize
                                onClicked: win.backend.playPos(modelData)
                                contentItem: RowLayout {
                                    Label {
                                        Layout.preferredWidth: nowPlaying.songSize * 2
                                        text: row.modelData + 1
                                        color: win.weak
                                        font: row.font
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        text: row.song?.title ?? ""
                                        elide: Text.ElideRight
                                        opacity: row.highlighted ? 1 : 0.8
                                        font: row.font
                                    }
                                    Label {
                                        text: row.song?.length ?? ""
                                        color: win.weak
                                        font.family: "monospace"
                                        font.pixelSize: nowPlaying.songSize
                                    }
                                }
                                Rectangle {
                                    anchors.fill: parent
                                    visible: row.cursor
                                    color: "transparent"
                                    border.color: "white"
                                    border.width: 2
                                }
                            }
                        }
                    }

                    CoverPage {
                        id: optionsPage
                        anchors.fill: parent
                        visible: win.options !== ""
                        npScale: win.backend.setup.npScale
                        art: win.options !== "" ? win.cover(win.options, 1024) : ""
                        readonly property var item: (win.queue, win.albums, win.options !== "" ? win.backend.details(win.options) : null)

                        Heading {
                            size: optionsPage.textSize
                            title: optionsPage.item?.title ?? ""
                            subtitle: optionsPage.item?.subtitle ?? ""
                        }
                        RowLayout {
                            visible: win.stage === "menu"
                            Layout.alignment: Qt.AlignHCenter
                            Tile {
                                key: "a"
                                text: "Add to"
                                onClicked: win.setStage("playlists")
                            }
                            Tile {
                                key: "q"
                                text: "Queue"
                                onClicked: win.runOption("queue", "")
                            }
                            Tile {
                                key: "n"
                                text: "New"
                                onClicked: win.setStage("name")
                            }
                        }
                        GridLayout {
                            visible: win.stage === "playlists"
                            Layout.alignment: Qt.AlignHCenter
                            columns: Math.max(1, Math.floor(optionsPage.width / (optionsPage.wide ? 300 : 150)))
                            Repeater {
                                model: win.backend.playlists.slice(0, 9)
                                Tile {
                                    required property string modelData
                                    required property int index
                                    key: String(index + 1)
                                    text: modelData
                                    onClicked: win.runOption("add", modelData)
                                }
                            }
                        }
                        Label {
                            visible: win.stage === "playlists" && win.backend.playlists.length === 0
                            Layout.alignment: Qt.AlignHCenter
                            text: "No playlists yet"
                            color: win.weak
                        }
                        TextField {
                            id: playlistName
                            visible: win.stage === "name"
                            Layout.fillWidth: true
                            placeholderText: "Playlist name"
                            Keys.onPressed: event => event.accepted = win.handleKey(event)
                            onAccepted: if (text.trim() !== "") win.runOption("new", text.trim())
                        }
                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar {}
                            model: optionsPage.item?.rows ?? []
                            delegate: RowLayout {
                                id: detail
                                required property var modelData
                                readonly property real size: optionsPage.textSize * 0.92
                                width: ListView.view.width
                                height: size * 2
                                Label {
                                    Layout.preferredWidth: detail.size * 8
                                    Layout.leftMargin: detail.size * 0.6
                                    text: detail.modelData[0]
                                    elide: Text.ElideRight
                                    color: win.weak
                                    font.pixelSize: detail.size
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: detail.modelData[1]
                                    elide: Text.ElideRight
                                    opacity: 0.8
                                    font.pixelSize: detail.size
                                }
                            }
                        }
                    }
                }

                // The albums.
                ColumnLayout {
                    visible: win.options === "" ? !win.twoPages || !win.single || win.page === 0 : win.twoPages && !win.single
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 1
                    Layout.preferredHeight: 1

                    HoverHandler {
                        onPointChanged: if (hovered) win.follow(0, point.scenePosition)
                    }

                    Label {
                        visible: text !== ""
                        Layout.fillWidth: true
                        text: win.backend.error
                        wrapMode: Text.Wrap
                        color: "#f87171"
                    }
                    TextField {
                        id: albumSearch
                        visible: win.modes[0] === "search"
                        Layout.fillWidth: true
                        placeholderText: "Search albums"
                        Keys.onPressed: event => event.accepted = win.handleKey(event)
                    }
                    Label {
                        visible: win.modes[0] === "sort"
                        text: "Sort by:"
                    }
                    Flow {
                        visible: win.modes[0] === "sort"
                        Layout.fillWidth: true
                        spacing: 8
                        Repeater {
                            model: [["a", "Artist"], ["t", "Title"], ["y", "Year"], ["n", "New"], ["r", "Random"], ["f", "Flip"]]
                            Tile {
                                required property var modelData
                                key: modelData[0]
                                text: modelData[1]
                                bold: key === "f" ? win.flipped : key === win.sort
                                onClicked: win.pickSort(0, key)
                            }
                        }
                    }
                    Item {
                        id: gridArea
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        GridView {
                            id: grid
                            readonly property int gap: 8
                            // Covers grow from 180 so the columns fill the width.
                            readonly property int columns: Math.max(1, Math.floor((gridArea.width + gap) / (180 + gap)))
                            readonly property int side: Math.max(1, cellWidth - gap)
                            // Thumbnails come in 128 px steps, so resizing reuses cached files.
                            readonly property int pixels: Math.max(2, Math.min(8, Math.ceil(side * win.zoom * Screen.devicePixelRatio / 128))) * 128
                            width: gridArea.width + gap
                            height: gridArea.height
                            cellWidth: Math.floor((gridArea.width + gap) / columns)
                            cellHeight: side + 56
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            highlightMoveDuration: 0
                            model: (win.albums, win.backend.grid(win.sort, win.flipped, win.seed, albumSearch.text))
                            delegate: Item {
                                id: cell
                                required property int modelData
                                required property int index
                                readonly property var album: win.albums[modelData]
                                readonly property bool cursor: GridView.isCurrentItem && win.active && win.page === 0 && win.mode !== "sort"
                                width: grid.cellWidth
                                height: grid.cellHeight

                                Rectangle {
                                    id: art
                                    width: grid.side
                                    height: grid.side
                                    color: "#111113"
                                    Image {
                                        anchors.fill: parent
                                        source: cell.album ? win.cover(cell.album.dir, grid.pixels) : ""
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: false // no blank frame when a search rebuilds the grid
                                        mipmap: true
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        color: "transparent"
                                        visible: cell.cursor || mouse.hovered
                                        border.color: "white"
                                        border.width: cell.cursor ? 3 : 1
                                    }
                                    HoverHandler {
                                        id: mouse
                                        cursorShape: Qt.PointingHandCursor
                                    }
                                    TapHandler {
                                        onTapped: win.backend.playAlbum(cell.album.dir)
                                    }
                                }
                                Column {
                                    anchors.top: art.bottom
                                    anchors.topMargin: 6
                                    width: grid.side
                                    Label {
                                        width: parent.width
                                        text: cell.album?.name ?? ""
                                        elide: Text.ElideRight
                                    }
                                    Label {
                                        width: parent.width
                                        text: !cell.album ? "" : cell.album.year ? cell.album.artist + " · " + cell.album.year : cell.album.artist
                                        elide: Text.ElideRight
                                        color: win.weak
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // The playbar: the progress line, three buttons, the song and the time.
            Slider {
                id: progress
                visible: win.twoPages
                Layout.fillWidth: true
                padding: 0
                focusPolicy: Qt.NoFocus
                palette.highlight: "#e4e4e7"
                enabled: win.status.duration > 0
                to: Math.max(1, win.status.duration)
                onPressedChanged: if (!pressed) win.backend.seek(value)
                // Follow the player, except while being dragged.
                Binding on value {
                    when: !progress.pressed
                    value: win.status.elapsed
                    restoreMode: Binding.RestoreNone
                }
            }
            RowLayout {
                visible: win.twoPages
                Layout.leftMargin: 8
                Layout.rightMargin: 8
                Layout.bottomMargin: 4

                component Control: ToolButton {
                    property string glyph
                    focusPolicy: Qt.NoFocus
                    display: AbstractButton.IconOnly
                    icon.color: win.palette.windowText
                    icon.source: "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'><path d='" + glyph + "'/></svg>"
                }
                Control {
                    glyph: "M3 3h2v10H3zM13 3v10L5 8z"
                    onClicked: win.backend.previous()
                }
                Control {
                    glyph: win.status.active ? "M4 3h3v10H4zM9 3h3v10H9z" : "M4 3l9 5-9 5z"
                    highlighted: true
                    onClicked: win.backend.toggle()
                }
                Control {
                    glyph: "M11 3h2v10h-2zM3 3l8 5-8 5z"
                    onClicked: win.backend.next()
                }
                // Clicking the song's name switches the focus.
                Label {
                    Layout.fillWidth: true
                    Layout.leftMargin: 8
                    text: !win.current ? "" : win.current.artist ? win.current.title + " — " + win.current.artist : win.current.title
                    elide: Text.ElideRight
                    font.pixelSize: 17
                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }
                    TapHandler {
                        onTapped: win.focusPage = 1 - win.focusPage
                    }
                }
                Label {
                    text: win.fmtTime(progress.pressed ? progress.value : win.status.elapsed) + " / " + win.fmtTime(win.status.duration)
                    color: win.weak
                    font.family: "monospace"
                }
            }
        }
    }

    // The list of keybinds; Escape, the help key or a click outside closes it.
    Popup {
        id: help
        anchors.centerIn: Overlay.overlay
        modal: true
        focus: true
        padding: 16
        scale: win.zoom
        onClosed: win.refocus()

        contentItem: Column {
            spacing: 10
            focus: true
            Keys.onPressed: event => {
                if (event.text === win.keys.help)
                    help.close();
            }
            Label {
                text: "Keybinds"
                font.bold: true
            }
            Grid {
                columns: 2
                columnSpacing: 24
                rowSpacing: 5
                Repeater {
                    model: [
                        "Search the albums or the songs", win.keys.search,
                        "Sort the albums or the songs", win.keys.sort,
                        "Options for the highlighted item (or the playing one)", win.keys.options,
                        "Switch the view (split / single)", win.keys.view,
                        "Show this list", win.keys.help,
                        "Up", win.keys.up,
                        "Down", win.keys.down,
                        "Left", win.keys.left,
                        "Right", win.keys.right,
                        "Play the selected", "Enter",
                        "Play / pause", "Space",
                        "Switch the focus (now playing / albums)", "Tab",
                        "Close, then unfocus", "Esc",
                        "Zoom in", "Ctrl +",
                        "Zoom out", "Ctrl -"
                    ]
                    Label {
                        required property string modelData
                        required property int index
                        text: modelData.length === 1 ? modelData.toUpperCase() : modelData
                        color: index % 2 ? win.weak : win.palette.windowText
                    }
                }
            }
        }
    }
}
