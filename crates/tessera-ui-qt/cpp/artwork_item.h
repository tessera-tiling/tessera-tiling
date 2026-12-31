// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <QtCore/QByteArray>
#include <QtCore/QTimer>
#include <QtCore/QPointer>
#include <QtQuick/QQuickPaintedItem>
#include <QtQuick/QQuickWindow>

class TesseraArtworkItem : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)
    Q_PROPERTY(bool wakePending READ wakePending NOTIFY wakePendingChanged)
    // Whether the shown window of the item can be seen: false while it is minimized, or while the
    // window system says that nothing of it is on a screen.
    Q_PROPERTY(bool exposed READ exposed NOTIFY exposedChanged)
    Q_PROPERTY(QObject *player READ player WRITE setPlayer)
public:
    explicit TesseraArtworkItem(QQuickItem *parent = nullptr);
    void paint(QPainter *painter) override;
    bool ready() const { return !pixels_.isEmpty(); }
    bool wakePending() const { return timer_.isActive(); }
    bool exposed() const { return exposed_; }
    QObject *player() const { return player_; }
    void setPlayer(QObject *player);
protected:
    void itemChange(ItemChange change, const ItemChangeData &value) override;
    bool eventFilter(QObject *watched, QEvent *event) override;
public slots:
    void showFrame(const QByteArray &pixels, int width, int height);
    Q_INVOKABLE void clearFrame();
    Q_INVOKABLE void scheduleWake(int delay);
    Q_INVOKABLE void cancelWake();

signals:
    void wake();

    void readyChanged();
    void wakePendingChanged();
    void exposedChanged();
private:
    void takePostedFrame();
    void readExposed();
    QPointer<QQuickWindow> watched_;
    bool exposed_ = true;
    QMetaObject::Connection frameStart_;
    QPointer<QObject> player_;
    QByteArray pixels_;
    int width_ = 0;
    int height_ = 0;
    QTimer timer_;
};

void register_tessera_artwork_item();
