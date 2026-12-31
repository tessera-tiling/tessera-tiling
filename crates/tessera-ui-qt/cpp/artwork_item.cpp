// SPDX-License-Identifier: GPL-3.0-or-later
#include "artwork_item.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtGui/QImage>
#include <QtGui/QPainter>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickWindow>

TesseraArtworkItem::TesseraArtworkItem(QQuickItem *parent)
    : QQuickPaintedItem(parent) {
    timer_.setSingleShot(true);
    connect(&timer_, &QTimer::timeout, this, [this] { emit wakePendingChanged(); emit wake(); });
}

void TesseraArtworkItem::setPlayer(QObject *player) {
    if (player_ == player) return;
    if (player_) {
        disconnect(player_, nullptr, this, nullptr);
    }
    player_ = player;
    if (player_) {
        connect(player_, SIGNAL(frameReady(QByteArray,int,int)), this, SLOT(showFrame(QByteArray,int,int)));
        connect(player_, SIGNAL(clearFrame()), this, SLOT(clearFrame()));
        connect(player_, SIGNAL(scheduleWake(int)), this, SLOT(scheduleWake(int)));
        connect(player_, SIGNAL(cancelWake()), this, SLOT(cancelWake()));
    }
}

// The frame about to be drawn takes what the worker has already posted for an empty place: the
// event loop would hand it over only after that frame. Nothing is waited for.
void TesseraArtworkItem::takePostedFrame() {
    if (pixels_.isEmpty() && player_) {
        QCoreApplication::sendPostedEvents(player_, QEvent::MetaCall);
    }
}

// A window that is not shown reads as exposed: its visibility already stops the picture, and the
// first frame of a window that opens must not be taken for a restored one.
void TesseraArtworkItem::readExposed() {
    const bool exposed = !watched_ || !watched_->isVisible()
        || (watched_->isExposed() && !(watched_->windowStates() & Qt::WindowMinimized));
    if (exposed_ == exposed) return;
    exposed_ = exposed;
    emit exposedChanged();
}

bool TesseraArtworkItem::eventFilter(QObject *watched, QEvent *event) {
    // Qt updates the window before it sends either event.
    if (watched == watched_
        && (event->type() == QEvent::Expose || event->type() == QEvent::WindowStateChange)) {
        readExposed();
    }
    return QQuickPaintedItem::eventFilter(watched, event);
}

void TesseraArtworkItem::itemChange(ItemChange change, const ItemChangeData &value) {
    if (change == ItemSceneChange) {
        disconnect(frameStart_);
        if (watched_) watched_->removeEventFilter(this);
        watched_ = value.window;
        if (value.window) {
            value.window->installEventFilter(this);
            // Emitted on the GUI thread, after polishing and before the scene graph syncs.
            frameStart_ = connect(value.window, &QQuickWindow::afterAnimating, this,
                                  &TesseraArtworkItem::takePostedFrame);
        }
    }
    QQuickPaintedItem::itemChange(change, value);
    if (change == ItemSceneChange) readExposed();
}

void TesseraArtworkItem::paint(QPainter *painter) {
    if (pixels_.isEmpty()) return;
    const QImage image(reinterpret_cast<const uchar *>(pixels_.constData()), width_, height_,
                       width_ * 4, QImage::Format_RGBA8888_Premultiplied);
    QSizeF size = image.size();
    size.scale(boundingRect().size(), Qt::KeepAspectRatio);
    const QRectF target(QPointF((width() - size.width()) / 2, (height() - size.height()) / 2), size);
    painter->drawImage(target, image);
}

void TesseraArtworkItem::showFrame(const QByteArray &pixels, int width, int height) {
    if (width <= 0 || height <= 0 || qint64(width) * height * 4 != pixels.size()) return;
    const bool wasReady = ready();
    pixels_ = pixels;
    width_ = width;
    height_ = height;
    if (!wasReady) emit readyChanged();
    update();
}

void TesseraArtworkItem::clearFrame() {
    const bool wasReady = ready();
    pixels_.clear();
    width_ = height_ = 0;
    if (wasReady) emit readyChanged();
    update();
}

void TesseraArtworkItem::scheduleWake(int delay) { timer_.start(delay); emit wakePendingChanged(); }
void TesseraArtworkItem::cancelWake() { if (timer_.isActive()) { timer_.stop(); emit wakePendingChanged(); } }

void register_tessera_artwork_item() {
    static const int type = qmlRegisterType<TesseraArtworkItem>(
        "app.tesseratiling.tessera", 1, 0, "RasterArtwork");
    (void)type;
}
